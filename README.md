# Mouse RS7 Controller (Tauri Desktop App)

Software desktop multiplataforma (Windows, Linux, macOS) desenvolvido com o framework **Tauri 2.0** e **Rust**, baseado em engenharia reversa do driver e utilitário original do mouse **RS7 1.2** (`DeviceDriver.exe` / `YJXUI.dll`).

---

## 🚀 Funcionalidades Implementadas

- **Visualização da Bateria em Tempo Real**:
  - Exibição percentual numérica (0% a 100%).
  - Barra de carregamento dinâmica com transição de cores (Verde > 50%, Amarelo 20-50%, Vermelho < 20%).
  - Indicador animado de carregamento ativo via cabo USB.
- **Detecção do Tipo de Conexão**:
  - Identificação e exibição do modo atual: **Cabo USB**, **2.4 GHz Wireless** ou **Bluetooth (BLE)**.
  - Painel de simulação interativo para testes de alternância de modos.
- **Configurações de DPI & Sensor**:
  - Ajuste de sensibilidade de **50 a 26.000 DPI** em passos de 50.
  - Até 6 estágios de DPI configuráveis com seletor de cores RGB personalizadas para o LED indicador.
  - Taxa de atualização (Polling Rate): **125 Hz**, **250 Hz**, **500 Hz**, **1.000 Hz**, **2.000 Hz**, **4.000 Hz** e **8.000 Hz**.
  - Distância de Levantamento (**LOD**): 1.0 mm (baixa) e 2.0 mm (alta).
  - Parâmetros avançados do sensor óptico: **Motion Sync**, **Angle Snap** e **Ripple Control**.
- **Tempo de Debounce**:
  - Ajuste de **0 ms a 20 ms** via slider com atualização de pacotes de controle.
- **Mapeamento de Ações dos 8 Botões**:
  - Diagrama visual interativo com marcação dos 8 botões físicos do mouse RS7.
  - Reatribuição de funções: Clique Esquerdo, Clique Direito, Clique Central, Avançar, Voltar, Duplo Clique, DPI+, DPI-, Ciclar DPI, Ciclar Taxa de Relatório, Disparo Rápido (Fire Key), Precisão (Aim Key), Teclas de Teclado, Atalhos e Multimídia (Volume, Mudo, Play/Pause).
  - **Trava de Segurança no Botão 1** para proteção contra desativação acidental do clique principal.
- **Gerenciador de Macros**:
  - Criação e armazenamento de até 32 macros personalizadas.
  - Gravador de eventos de teclado e mouse com delays em milissegundos.
  - Modos de execução: N repetições fixas, repetição contínua enquanto pressionado ou até outro clique.
- **Exportação e Importação de Configurações**:
  - Exportação e importação em **XML** 100% compatível com a estrutura de arquivos do driver original RS7.
  - Exportação e importação em **JSON** moderno para facilidade de compartilhamento.
- **Restauração de Fábrica (Factory Reset)**:
  - Envio do comando de restauração padrão (`0x55 0x55 0xAA ...`) e redefinição dos parâmetros do perfil.
- **Inspetor de Protocolo & Pacotes HID**:
  - Console em tempo real exibindo a carga útil de 65 bytes e a validação do checksum para total transparência.

---

## 🔬 Protocolo de Comunicação do Mouse RS7

O mouse utiliza a interface USB HID `MI_02` para controle de configuração proprietário:

| Modo de Conexão | VID | PID | Interface |
| :--- | :--- | :--- | :--- |
| **Cabo USB** | `0xA8A4` | `0x2255` | `VID_A8A4&PID_2255&MI_02` |
| **2.4 GHz Sem Fio** | `0xA8A5` | `0x2255` | `VID_A8A5&PID_2255&MI_02` |
| **Bluetooth (BLE)** | N/A | `mouse RS7` | GATT Battery (`0x180F`) e HID (`0x1812`) |

### Estrutura do Pacote de Envio (Host -> Mouse: 65 Bytes)
- **Byte 0 (`0x00`)**: Report ID.
- **Byte 1 (`0x55`)**: Byte de sincronização / Magic Header.
- **Byte 2 (`CMD`)**:
  - `0x08`: Taxa de relatório e tempo de debounce.
  - `0x0F`: Configurações de sensor (LOD, Angle Snap, Ripple, Motion Sync).
  - `0x20` / `0x22` / `0x23`: Mapeamento de botões.
  - `0x30`: Níveis de DPI e cores RGB.
  - `0x55`: Reset de fábrica.
- **Byte 3 (`SUB`)**: Subcomando (`0xA5` ou `0xAE`).
- **Byte 4 (`CHK`)**: Checksum de 8 bits calculado como:
  $$\text{checksum} = \left(\sum_{i=5}^{64} \text{byte}[i]\right) \pmod{256}$$
- **Bytes 5 a 64**: Carga de dados (Payload).

### Estrutura das Notificações (Mouse -> Host)
O mouse responde com cabeçalho `0xAA 0xFA [CMD] [VAL1] [VAL2]`:
- **`0xD0` (Bateria)**: `VAL1` = Porcentagem (0-100), `VAL2` = Estado de Carregamento (`1` = Carregando, `0` = Bateria).
- **`0x10` (DPI)**: `VAL1` = Estágio de DPI selecionado (1 a 6).
- **`0x11` (Polling Rate)**: `VAL1` = Código da taxa (1=125Hz, 2=250Hz, 3=500Hz, 4=1000Hz, 5=2000Hz, 6=4000Hz, 7=8000Hz).
- **`0x50` / `0x60` (Conexão)**: Alternância entre USB, 2.4GHz ou Bluetooth.

---

## 🛠️ Compilação e Execução Multiplataforma

### Pré-requisitos
- **Node.js** (v18+) e **npm**
- **Rust** (v1.75+) e **Cargo**

### 1. No Windows
```powershell
# Instalar dependências e preparar frontend
npm install
npm run build

# Executar testes unitários do protocolo e XML
cargo test --manifest-path src-tauri/Cargo.toml

# Executar a aplicação em desenvolvimento
npx tauri dev

# Compilar binário executável final de release
npx tauri build
```
O executável compilado estará localizado em `src-tauri/target/release/mouse-rs7-controller.exe`.

### 2. No Linux (Ubuntu / Debian / Fedora / Arch)
Instale os pacotes de desenvolvimento WebKit e HID:
```bash
# Ubuntu / Debian:
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libudev-dev libusb-1.0-0-dev

# Fedora:
sudo dnf install -y webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel systemd-devel libusb1-devel

# Compilar e executar:
npm run build
npx tauri dev
```

### 3. No macOS
```bash
# No macOS, hidapi utiliza o framework IOKit nativo do sistema
npm run build
npx tauri dev
```

---

## 🧪 Testes Unitários

O projeto conta com suíte de testes unitários automatizados validando a engenharia reversa do protocolo:
- `protocol::tests::test_checksum_calculation`: Valida a fórmula do checksum de 8 bits.
- `protocol::tests::test_report_rate_packet`: Valida a codificação da taxa de relatório (1000Hz).
- `protocol::tests::test_debounce_packet`: Valida o pacote de debounce de 0 a 20ms.
- `protocol::tests::test_dpi_packet`: Valida a serialização dos estágios e cores de DPI.
- `protocol::tests::test_parse_battery_notification`: Valida o decodificador de notificações assíncronas de bateria.
- `config::tests::test_profile_xml_roundtrip`: Valida exportação e importação do XML original do RS7.
- `config::tests::test_macro_xml_roundtrip`: Valida serialização e desserialização de macros.

Para rodar os testes:
```bash
cargo test --manifest-path src-tauri/Cargo.toml
```
Saída dos testes:
```
running 7 tests
test protocol::tests::test_checksum_calculation ... ok
test protocol::tests::test_debounce_packet ... ok
test protocol::tests::test_dpi_packet ... ok
test protocol::tests::test_parse_battery_notification ... ok
test protocol::tests::test_report_rate_packet ... ok
test config::tests::test_macro_xml_roundtrip ... ok
test config::tests::test_profile_xml_roundtrip ... ok

test result: ok. 7 passed; 0 failed
```

