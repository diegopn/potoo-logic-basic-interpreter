use crate::Operation;

pub(super) fn validate_host_argument_count(
    operation: Operation,
    count: usize,
) -> Result<(), String> {
    let valid = match operation {
        Operation::Background | Operation::StopSound | Operation::BoxAdd => count == 1,
        Operation::Draw | Operation::Play | Operation::PrintDraw => (1..=2).contains(&count),
        Operation::Component
        | Operation::BoxPosition
        | Operation::BoxTitle
        | Operation::PrintPosition => count == 2,
        Operation::RemoveButtons
        | Operation::BoxActivate
        | Operation::BoxNew
        | Operation::BoxDeactivate
        | Operation::PrintNewPage
        | Operation::PrintFinish => count == 0,
        Operation::PrintWrite => count >= 1,
        _ => true,
    };
    if valid {
        Ok(())
    } else {
        Err(format!(
            "{operation:?} received an invalid number of arguments"
        ))
    }
}

pub(super) fn validate_database_argument_count(
    operation: Operation,
    count: usize,
) -> Result<(), String> {
    let valid = match operation {
        Operation::DatabaseOpen => (1..=2).contains(&count),
        Operation::DatabaseClose | Operation::DatabaseAppend | Operation::DatabaseCompact => {
            count == 1
        }
        Operation::DatabaseRead | Operation::DatabaseDelete => count == 2,
        Operation::DatabaseOrder => count >= 2,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(format!(
            "{operation:?} received an invalid number of arguments"
        ))
    }
}

pub(super) fn reserved(name: &str) -> bool {
    const WORDS: &str = "
        MEMORIA POSICIONE ESCREVA LIMPAJANELA SE CASOCONTRARIO FIMSE VAPARA
        FIMPROGRAMA FIMJANELA SIM NAO E OU ENTRATEXTO
        MENSAGEM FUNDO FONTE JANELA COMPONENTE AGUARDE CRIA FIMCRIA DESENHE
        DESENHEOBJETOS POSICIONEOBJETO TRANSPARENTE SOM FIMSOM VIDEO TESTAMOUSE
        EXECUTE RETORNE UNIR SEPARE DATA HORA FORMATA PROCUREMATRIZ ENTRE
        GRAVAMEMORIA CARREGAMEMORIA APAGAMEMORIA REORGANIZAMEMORIA CARREGAPROGRAMA
        MENU FIMMENU BOTAO FIMBOTAO RGB IMP ALEATORIO
        BD FIMBD ABREBD FECHABD ADICIONAREGISTRO LEREGISTRO ORDEMBD PROCURE TOTALREGISTROS
        LIMPABD EXCLUIREGISTRO NOVAPAGINA
        RETORNO LINHAMOUSE COLUNAMOUSE CLIQUEMOUSE CORATUAL AZUL VERMELHO VERDE AMARELO
        AZULCLARO AZULESCURO VERMELHOESCURO VERDEESCURO AMARELOESCURO RETORNOBOX
        TOTALFONTES PASTAPROGRAMA PRETO BRANCO PASTAWINDOWS AREATRABALHO MENUPROGRAMAS
        EDTOTAL EDCOLUNA EDTEXTOCAMPO TESTABOTAO CLIQUEOBJETO CLIQUEBOTAO
        BOXPOSICAO BOXCONFIG BOXTITULO BOXATIVA BOXADD BOXNEW BOXDESATIVA
    ";
    WORDS.split_ascii_whitespace().any(|word| word == name)
}

pub(super) fn builtin(name: &str) -> bool {
    matches!(
        name,
        "UNIR"
            | "SEPARE"
            | "FORMATA"
            | "ALINHA"
            | "RGB"
            | "ALEATORIO"
            | "ENTRE"
            | "DATA"
            | "HORA"
            | "TESTAMOUSE"
            | "TOTALREGISTROS"
            | "PROCURE"
    )
}

pub(super) fn builtin_takes_arguments(name: &str) -> bool {
    matches!(
        name,
        "UNIR"
            | "SEPARE"
            | "FORMATA"
            | "ALINHA"
            | "RGB"
            | "ALEATORIO"
            | "ENTRE"
            | "TOTALREGISTROS"
            | "PROCURE"
    )
}

pub(super) fn reserved_value(name: &str) -> bool {
    matches!(
        name,
        "LINHAMOUSE"
            | "COLUNAMOUSE"
            | "CLIQUEMOUSE"
            | "CORATUAL"
            | "RETORNOBOX"
            | "TOTALFONTES"
            | "PASTAPROGRAMA"
            | "PASTAWINDOWS"
            | "AREATRABALHO"
            | "MENUPROGRAMAS"
            | "EDTOTAL"
            | "EDCOLUNA"
            | "EDTEXTOCAMPO"
            | "TESTABOTAO"
            | "AZUL"
            | "VERMELHO"
            | "VERDE"
            | "AMARELO"
            | "AZULCLARO"
            | "AZULESCURO"
            | "VERMELHOESCURO"
            | "VERDEESCURO"
            | "AMARELOESCURO"
            | "PRETO"
            | "BRANCO"
    )
}

pub(super) fn string_constant(name: &str) -> bool {
    matches!(
        name,
        "PADRAO"
            | "DIR"
            | "ESQ"
            | "PRIMEIRO"
            | "ULTIMO"
            | "PROXIMO"
            | "SEQUENCIAL"
            | "FRENTE"
            | "ATRAS"
            | "OPACO"
            | "NORMAL"
            | "OTIMIZADO"
            | "CORTRANSPARENTE"
            | "MODO"
            | "OBJETO"
            | "SOM"
            | "ESPECIAL"
    )
}

pub(super) fn host_operation(name: &str) -> Option<Operation> {
    Some(match name {
        "FUNDO" => Operation::Background,
        "FONTE" => Operation::Font,
        "JANELA" => Operation::ConfigureWindow,
        "DESENHE" => Operation::Draw,
        "DESENHEOBJETOS" => Operation::DrawObjects,
        "POSICIONEOBJETO" => Operation::PositionObject,
        "TRANSPARENTE" => Operation::Transparency,
        "SOM" => Operation::Play,
        "FIMSOM" => Operation::StopSound,
        "VIDEO" => Operation::Video,
        "TESTAMOUSE" => Operation::MouseButtons,
        "COMPONENTE" => Operation::Component,
        "MENU" => Operation::Menu,
        "FIMMENU" => Operation::Menu,
        "BOTAO" => Operation::Buttons,
        "FIMBOTAO" => Operation::RemoveButtons,
        "IMP" => Operation::PrintWrite,
        "GRAVAMEMORIA" => Operation::ReservedMemory,
        "CARREGAMEMORIA" => Operation::ReservedMemory,
        "APAGAMEMORIA" => Operation::ReservedMemory,
        "REORGANIZAMEMORIA" => Operation::ReservedMemory,
        "DATA" => Operation::Date,
        "HORA" => Operation::Time,
        "PROCUREMATRIZ" => Operation::ReservedMemory,
        "ABREBD" => Operation::DatabaseOpen,
        "EXCLUIREGISTRO" => Operation::DatabaseDelete,
        "FECHABD" => Operation::DatabaseClose,
        "ADICIONAREGISTRO" => Operation::DatabaseAppend,
        "LEREGISTRO" => Operation::DatabaseRead,
        "ORDEMBD" => Operation::DatabaseOrder,
        "PROCURE" => Operation::DatabaseFind,
        "TOTALREGISTROS" => Operation::DatabaseCount,
        "LIMPABD" => Operation::DatabaseCompact,
        "BOXPOSICAO" => Operation::BoxPosition,
        "BOXCONFIG" => Operation::BoxConfig,
        "BOXTITULO" => Operation::BoxTitle,
        "BOXATIVA" => Operation::BoxActivate,
        "BOXADD" => Operation::BoxAdd,
        "BOXNEW" => Operation::BoxNew,
        "BOXDESATIVA" => Operation::BoxDeactivate,
        _ => return None,
    })
}
