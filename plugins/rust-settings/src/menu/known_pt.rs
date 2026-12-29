//! Portuguese texts for the entries of known.rs people meet most: those of Windows, the graphics drivers and the archivers.
//! An entry that is not here is shown in English.

pub(super) fn describe(clsid: &str) -> Option<&'static str> {
    TEXTS.iter().find(|(id, _)| id.eq_ignore_ascii_case(clsid)).map(|(_, text)| *text)
}

const TEXTS: &[(&str, &str)] = &[
    ("{09799AFB-AD67-11D1-ABCD-00C04FC30936}", "Abrir com: escolher o programa que abre o arquivo"),
    ("{F81E9010-6EA4-11CE-A7FF-00AA003CA9F6}", "Conceder acesso a: compartilhamento clássico de arquivos"),
    ("{E2BF9676-5F8F-435C-97EB-11607A5BEDF7}", "Compartilhar: por proximidade ou com um aplicativo"),
    ("{A470F8CF-A1E8-4F65-8335-227475AA5C46}", "Criptografar (EFS): proteger ou liberar arquivos e pastas"),
    ("{E61BF828-5E63-4287-BEF1-60B1A4FDE0E3}", "Pastas de Trabalho: gerenciar e sincronizar"),
    ("{CB3D0F55-BC2C-4C1A-85ED-23ED75B5106B}", "OneDrive: compartilhar, manter no dispositivo ou liberar espaço"),
    ("{596AB062-B4D2-4215-9F74-E9109B0A8153}", "Restaurar versões anteriores: do histórico ou de pontos de restauração"),
    ("{3DAD6C5D-2167-4CAE-9914-F99E41C12CFA}", "Incluir na biblioteca: juntar a pasta a uma biblioteca"),
    ("{7BA4C740-9E81-11CF-99D3-00AA004AE837}", "Enviar para: área de trabalho, pasta compactada, e-mail e outros"),
    ("{470C0EBD-5D73-4D58-9CED-E91E22E23282}", "Fixar em Iniciar: programa ou arquivo"),
    ("{A2A9545D-A0C2-42B4-9708-A0B2BADD77C8}", "Fixar no menu Iniciar (Windows antigo)"),
    ("{90AA3A4E-1CBA-4233-B8BB-535773D48449}", "Fixar na barra de tarefas"),
    ("{09A47860-11B0-4DA5-AFA5-26D86198A780}", "Microsoft Defender: verificar os itens escolhidos"),
    ("{7AD84985-87B4-4A16-BE58-8B72A5B390F7}", "Transmitir para dispositivo: TV ou tela sem fio"),
    ("{FFF2A43C-56B9-4BF5-9A79-CC6D4285608A}", "Girar imagem: para a esquerda ou a direita"),
    ("{C2FBB630-2971-11D1-A18C-00C04FD75D13}", "Copiar para pasta: escolher o destino"),
    ("{C2FBB631-2971-11D1-A18C-00C04FD75D13}", "Mover para pasta: escolher o destino"),
    ("{BD472F60-27FA-11CF-B8B4-444553540000}", "Compactar em ZIP: pasta compactada do Windows"),
    ("{D969A300-E7FF-11D0-A93B-00A0C90F2719}", "Novo: criar pasta ou arquivo"),
    ("{86CA1AA0-34AA-4E8B-A509-50C905BAE2A2}", "Menu novo do Windows 11"),
    ("{51668040-5E31-4023-BBE3-149163BD80F1}", "Menu novo do Windows 11 (versão 26H2)"),
    ("{9F156763-7844-4DC4-B2B1-901F640F5155}", "Abrir no Terminal: Windows Terminal nesta pasta"),
    ("{776DBC8D-7347-478C-8D71-791E12EF49D8}", "Compartilhar pelo Skype"),
    ("{59099400-57FF-11CE-BD94-0020AF85B590}", "Copiar disquete (recurso antigo)"),
    ("{85BBD920-42A0-1069-A2E4-08002B30309D}", "Porta-arquivos (recurso antigo)"),
    ("{6B9228DA-9C15-419E-856C-19E768A13BDC}", "Gadgets da área de trabalho (recurso antigo)"),
    ("{474C98EE-CF3D-41F5-80E3-4AAB0AB04301}", "Arquivos offline: manter sempre disponível sem conexão"),
    ("{A929C4CE-FD36-4270-B4F5-34ECAC5BD63C}", "NVIDIA: executar com o processador gráfico"),
    ("{E97DEC16-A50D-49BB-AE24-CF682282E08D}", "NVIDIA: trocar a placa que desenha em OpenGL"),
    ("{3D1975AF-48C6-4F8E-A182-BE0E08FA86A9}", "Painel de Controle da NVIDIA"),
    ("{9B5F5829-A529-4B12-814A-E81BCB8D93FC}", "Configurações gráficas da Intel"),
    ("{3AB1675A-CCFF-11D2-8B20-00A0C93CB1F4}", "Configurações gráficas da Intel (antigas)"),
    ("{5E2121EE-0300-11D4-8D3B-444553540000}", "Painel gráfico da AMD"),
    ("{23170F69-40C1-278A-1000-000100020000}", "7-Zip: extrair, compactar e testar arquivos"),
    ("{B41DB860-64E4-11D2-9906-E49FADC173CA}", "WinRAR (64 bits): extrair e compactar"),
    ("{B41DB860-8EE4-11D2-9906-E49FADC173CA}", "WinRAR (32 bits): extrair e compactar"),
    ("{E0D79304-84BE-11CE-9641-444553540000}", "WinZip: compactar, extrair e compartilhar"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_belongs_to_an_entry_that_is_known() {
        for (id, text) in TEXTS {
            assert!(super::super::known::KNOWN.iter().any(|(k, ..)| k == id), "{id}");
            assert!(!text.is_empty());
        }
    }
}
