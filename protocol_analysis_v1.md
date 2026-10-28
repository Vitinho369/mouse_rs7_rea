# Análise de Engenharia Reversa do Protocolo - Mouse RS7

## 1. Identificação do Dispositivo e Interfaces

A partir da análise dos binários `DeviceDriver.exe`, `YJXUI.dll` e do arquivo `config.xml`, foram identificados os seguintes identificadores de hardware e interfaces:

| Modo de Conexão | Vendor ID (VID) | Product ID (PID) | Interface HID / Endpoint | Identificador de Sistema |
| :--- | :--- | :--- | :--- | :--- |
| **Cabo USB** | `0xA8A4` | `0x2255` | Interface `MI_02` | `VID_A8A4&PID_2255&MI_02` |
| **Sem Fio 2.4GHz** | `0xA8A5` | `0x2255` | Interface `MI_02` | `VID_A8A5&PID_2255&MI_02` |
| **Bluetooth (BLE)** | Chipset Nordic | `mouse RS7` | GATT Battery + HID Services | UUIDs `0000180F` (Battery) e `00001812` (HID) |

---

## 2. Estrutura do Pacote de Comunicação HID

A comunicação de controle do mouse utiliza relatórios HID de tamanho fixo:
- **Tamanho do Buffer Windows (`WriteFile` / `ReadFile`)**: **65 bytes** (1 byte de Report ID `0x00` + 64 bytes de carga útil).
- **Tamanho da Carga Útil (Payload)**: **64 bytes**.

### 2.1 Formato dos Pacotes de Envio (Host -> Mouse)

```
Offset (Payload):
+----+----+----+----+----+----+----+----+----+----+----+ ... +----+
| 00 | 01 | 02 | 03 | 04 | 05 | 06 | 07 | 08 | 09 | 10 | ... | 63 |
+----+----+----+----+----+----+----+----+----+----+----+ ... +----+
|0x55| CMD| SUB| ...| CHK| D0 | D1 | D2 | D3 | D4 | D5 | ... | D58|
+----+----+----+----+----+----+----+----+----+----+----+ ... +----+
```

- **Byte 0 (`0x00`)**: Byte de sincronização / Magic Byte `0x55`.
- **Byte 1 (`CMD`)**: Categoria do comando:
  - `0x08`: Configurações básicas e taxa de atualização (Polling Rate).
  - `0x0F`: Parâmetros do sensor óptico (LOD, Angle Snap, Ripple Control, Motion Sync).
  - `0x20` / `0x22` / `0x23`: Mapeamento e acionamento de botões.
  - `0x30`: Níveis e estágios de DPI (DPI Stages, cores RGB e DPI ativo).
  - `0x55`: Reiniciar configurações de fábrica (Factory Reset).
- **Byte 2 (`SUB`)**: Subcomando / modo (`0xA5` ou `0xAE`).
- **Byte 3**: Parâmetro auxiliar / índice de estágio ou canal.
- **Byte 4 (`CHK`)**: **Checksum de Verificação** calculado como a soma de todos os bytes de dados subsequentes (bytes 5 a 63) módulo 256 (`(sum(bytes[5..63])) & 0xFF`).
- **Bytes 5 a 63**: Dados específicos do comando.

---

## 3. Formato das Notificações e Respostas (Mouse -> Host)

O mouse responde e envia notificações assíncronas no mesmo endpoint de leitura (`ReadFile`), estruturadas da seguinte forma:

```
Offset:
+------+------+------+------+------+------+
|  00  |  01  |  02  |  03  |  04  |  05  |
+------+------+------+------+------+------+
| 0xAA | 0xFA | TYPE | VAL1 | VAL2 | VAL3 |
+------+------+------+------+------+------+
```

- **Byte 0 (`0xAA`)**: Confirmação / ACK (`0xAA` indica sucesso).
- **Byte 1 (`0xFA`)**: Identificador de mensagem de retorno.
- **Byte 2 (`TYPE`)**: Tipo de notificação:
  - **`0xD0` (Bateria)**:
    - **`VAL1` (Byte 3)**: Porcentagem atual da bateria de 0 a 100 (`0x00` a `0x64`).
    - **`VAL2` (Byte 4)**: Estado de carregamento (`0x01` = Carregando, `0x00` = Em descarga / Bateria).
  - **`0x10` (Mudança de DPI)**:
    - **`VAL1` (Byte 3)**: Estágio atual do DPI selecionado (1 a 6).
  - **`0x11` (Taxa de Atualização / Polling Rate)**:
    - **`VAL1` (Byte 3)**: Índice da taxa de atualização:
      - `1` = 125 Hz
      - `2` = 250 Hz
      - `3` = 500 Hz
      - `4` = 1000 Hz
      - `5` = 2000 Hz
      - `6` = 4000 Hz
      - `7` = 8000 Hz
  - **`0x50` / `0x60` (Conexão)**:
    - Indica alternância entre Cabo USB, 2.4GHz ou Bluetooth.

---

## 4. Mapeamento de Botões (Códigos Internos)

Os botões do mouse possuem a seguinte representação de ação (Little-Endian de 16 bits):

| Código | Hex | Ação |
| :--- | :--- | :--- |
| `0x0120` | `0x20 0x01` | Clique Esquerdo (Left Click) |
| `0x0220` | `0x20 0x02` | Clique Direito (Right Click) |
| `0x0420` | `0x20 0x04` | Clique Central (Middle Click) |
| `0x0820` | `0x20 0x08` | Avançar (Forward / Botão Lateral 1) |
| `0x1020` | `0x20 0x10` | Voltar (Backward / Botão Lateral 2) |
| `0x5521` | `0x21 0x55` | Ciclar DPI (DPI Loop) |
| `0x0121` | `0x21 0x01` | DPI + |
| `0x0221` | `0x21 0x02` | DPI - |
| `0x0321` | `0x21 0x03` | Ciclar Polling Rate |
| `0x0421` | `0x21 0x04` | Tecla de Disparo Rápido (Fire Key) |
| `0x0521` | `0x21 0x05` | Tecla de Precisão (Aim Key) |
| `0x0000` | `0x00 0x00` | Desativado (Disabled) |

---

## 5. Estrutura de Arquivos de Configuração e Macros

Os perfis e macros originais do software são exportados/importados em XML:

### Exemplo de Perfil (`Profile.xml`):
```xml
<?xml version="1.0" encoding="UTF-8"?>
<profile>
  <profileinfo name="Perfil 1" debounce_time="4" lod="1.0" ripple="0" angle_snap="0" motion_sync="1">
    <keyitems>
      <item key_code="1" macro_type="1" macro_value="288" macro_value2="0" macro_value3="0" macro_desc="Left-Click"/>
      <item key_code="2" macro_type="1" macro_value="544" macro_value2="0" macro_value3="0" macro_desc="Right-Click"/>
      <item key_code="3" macro_type="1" macro_value="1056" macro_value2="0" macro_value3="0" macro_desc="Middle-Click"/>
      <item key_code="4" macro_type="1" macro_value="2080" macro_value2="0" macro_value3="0" macro_desc="Forward"/>
      <item key_code="5" macro_type="1" macro_value="4128" macro_value2="0" macro_value3="0" macro_desc="Backward"/>
      <item key_code="6" macro_type="1" macro_value="21845" macro_value2="0" macro_value3="0" macro_desc="DPI Loop"/>
      <item key_code="7" macro_type="1" macro_value="8481" macro_value2="0" macro_value3="0" macro_desc="Report Rate Loop"/>
      <item key_code="8" macro_type="1" macro_value="0" macro_value2="0" macro_value3="0" macro_desc="Profile Switch"/>
    </keyitems>
    <Mouse_DPI active_stage="1">
      <DPI1 value="800" color="#FF0000"/>
      <DPI2 value="1600" color="#0000FF"/>
      <DPI3 value="3200" color="#00FF00"/>
      <DPI4 value="6400" color="#FFFF00"/>
      <DPI5 value="12000" color="#00FFFF"/>
      <DPI6 value="26000" color="#FF00FF"/>
    </Mouse_DPI>
  </profileinfo>
</profile>
```

### Exemplo de Macro (`Macro.xml`):
```xml
<?xml version="1.0" encoding="UTF-8"?>
<macroinfo>
  <macro macro_name="Combo1" play_times="1" delay_type="0" delay_time="10">
    <macroitems>
      <item index="0" type="1" value="65" timestamp="50" desc="KeyDown: A"/>
      <item index="1" type="2" value="65" timestamp="50" desc="KeyUp: A"/>
    </macroitems>
  </macro>
</macroinfo>
```
