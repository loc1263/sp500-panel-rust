// Lectura de la tabla de posiciones (informationTable) de un 13F-HR.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Posicion {
    pub emisor: String,
    pub clase: String,
    pub cusip: String,
    pub valor: u64,
    pub acciones: u64,
    pub tipo: String,
    pub put_call: String,
}

fn desescapar(texto: &str) -> String {
    texto
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

// Extrae las posiciones del XML. La tabla es plana y sencilla, así que se recorre por etiquetas: se ignora el
// prefijo de espacio de nombres (`ns1:infoTable` e `infoTable` son lo mismo) y los atributos.
pub fn leer_tabla(xml: &str) -> Vec<Posicion> {
    let mut posiciones = Vec::new();
    let mut actual: Option<Posicion> = None;
    let mut etiqueta = String::new();
    let mut resto = xml;
    while let Some(inicio) = resto.find('<') {
        let Some(fin) = resto[inicio..].find('>') else { break };
        let marca = &resto[inicio + 1..inicio + fin];
        resto = &resto[inicio + fin + 1..];

        if marca.starts_with('?') || marca.starts_with('!') {
            continue;
        }
        let nombre = |m: &str| -> String {
            let sin_barra = m.trim_start_matches('/');
            let base = sin_barra
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            base.rsplit(':').next().unwrap_or("").to_string()
        };
        if marca.starts_with('/') {
            if nombre(marca) == "infoTable"
                && let Some(p) = actual.take()
            {
                posiciones.push(p);
            }
            etiqueta.clear();
            continue;
        }
        // El texto que sigue a una etiqueta de apertura pertenece a ella.
        etiqueta = nombre(marca);
        if etiqueta == "infoTable" && !marca.ends_with('/') {
            actual = Some(Posicion::default());
        }
        let valor = resto.split('<').next().unwrap_or("").trim();
        if let Some(p) = actual.as_mut() {
            let valor = desescapar(valor);
            match etiqueta.as_str() {
                "nameOfIssuer" => p.emisor = valor,
                "titleOfClass" => p.clase = valor,
                "cusip" => p.cusip = valor.to_uppercase(),
                "value" => p.valor = valor.replace(',', "").parse().unwrap_or(0),
                "sshPrnamt" => p.acciones = valor.replace(',', "").parse().unwrap_or(0),
                "sshPrnamtType" => p.tipo = valor,
                "putCall" => p.put_call = valor,
                _ => {}
            }
        }
    }
    posiciones
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIN_PREFIJO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<informationTable xmlns="http://www.sec.gov/edgar/document/thirteenf/informationtable">
  <infoTable>
    <nameOfIssuer>AT&amp;T INC</nameOfIssuer>
    <titleOfClass>COM</titleOfClass>
    <cusip>00206r102</cusip>
    <value>1500000</value>
    <shrsOrPrnAmt><sshPrnamt>70000</sshPrnamt><sshPrnamtType>SH</sshPrnamtType></shrsOrPrnAmt>
    <investmentDiscretion>DFND</investmentDiscretion>
  </infoTable>
  <infoTable>
    <nameOfIssuer>APPLE INC</nameOfIssuer>
    <titleOfClass>COM</titleOfClass>
    <cusip>037833100</cusip>
    <value>2500</value>
    <shrsOrPrnAmt><sshPrnamt>10</sshPrnamt><sshPrnamtType>SH</sshPrnamtType></shrsOrPrnAmt>
    <putCall>Put</putCall>
  </infoTable>
</informationTable>"#;

    #[test]
    fn lee_las_posiciones_y_desescapa_el_texto() {
        let p = leer_tabla(SIN_PREFIJO);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].emisor, "AT&T INC");
        assert_eq!(p[0].cusip, "00206R102");
        assert_eq!(
            (p[0].valor, p[0].acciones, p[0].tipo.as_str()),
            (1_500_000, 70_000, "SH")
        );
        assert_eq!(p[1].put_call, "Put");
        assert_eq!(p[0].put_call, "");
    }

    #[test]
    fn ignora_los_prefijos_de_espacio_de_nombres_y_los_atributos() {
        let xml = r#"<ns1:informationTable xmlns:ns1="x"><ns1:infoTable id="1">
            <ns1:nameOfIssuer>COCA COLA CO</ns1:nameOfIssuer><ns1:cusip>191216100</ns1:cusip>
            <ns1:value>34,400</ns1:value>
            <ns1:shrsOrPrnAmt><ns1:sshPrnamt>400000000</ns1:sshPrnamt><ns1:sshPrnamtType>SH</ns1:sshPrnamtType></ns1:shrsOrPrnAmt>
            </ns1:infoTable></ns1:informationTable>"#;
        let p = leer_tabla(xml);
        assert_eq!(p.len(), 1);
        assert_eq!(
            (p[0].emisor.as_str(), p[0].valor, p[0].acciones),
            ("COCA COLA CO", 34_400, 400_000_000)
        );
    }

    #[test]
    fn un_documento_sin_posiciones_devuelve_una_lista_vacia() {
        assert!(leer_tabla("<edgarSubmission><formData/></edgarSubmission>").is_empty());
        assert!(leer_tabla("").is_empty());
    }
}
