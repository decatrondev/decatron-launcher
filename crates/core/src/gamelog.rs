//! El registro del juego, para leerlo. Con la configuración de Mojang, Minecraft escribe cada mensaje
//! como un bloque XML; aquí se pasa a líneas normales. Las versiones y los mods que escriben texto
//! simple quedan igual.

/// Un bloque más largo que esto se deja tal cual (no es un mensaje del juego).
const MAX_EVENT: usize = 1024 * 1024;

#[derive(Default)]
pub struct Reader {
    event: String,
}

impl Reader {
    /// Recibe una línea y devuelve lo que hay que mostrar (nada, si el bloque sigue abierto).
    /// `clock` da la hora de un instante (milisegundos desde 1970).
    pub fn push(&mut self, line: &str, clock: impl Fn(i64) -> String) -> Option<String> {
        if self.event.is_empty() && !line.trim_start().starts_with("<log4j:Event") {
            return Some(line.to_string());
        }
        if !self.event.is_empty() {
            self.event.push('\n');
        }
        self.event.push_str(line);
        if line.trim_end().ends_with("</log4j:Event>") {
            let ev = std::mem::take(&mut self.event);
            return Some(pretty(&ev, clock).unwrap_or(ev));
        }
        if self.event.len() > MAX_EVENT {
            return Some(std::mem::take(&mut self.event));
        }
        None
    }

    /// Lo que quedó a medias al cerrarse el juego.
    pub fn finish(&mut self) -> Option<String> {
        Some(std::mem::take(&mut self.event)).filter(|s| !s.is_empty())
    }
}

fn pretty(ev: &str, clock: impl Fn(i64) -> String) -> Option<String> {
    let head = &ev[..ev.find('>')?];
    let time = attr(head, "timestamp").and_then(|t| t.parse().ok()).map(clock).unwrap_or_default();
    let level = attr(head, "level").unwrap_or("INFO");
    let msg = cdata(ev, "log4j:Message").unwrap_or_default();
    let mut out = format!("[{time}] [{level}] {msg}");
    if let Some(t) = cdata(ev, "log4j:Throwable") {
        out.push('\n');
        out.push_str(t.trim_end());
    }
    Some(out)
}

fn attr<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    let rest = head.split_once(&format!(" {name}=\""))?.1;
    Some(rest.split_once('"')?.0)
}

fn cdata<'a>(ev: &'a str, tag: &str) -> Option<&'a str> {
    let rest = ev.split_once(&format!("<{tag}><![CDATA["))?.1;
    Some(rest.split_once(&format!("]]></{tag}>"))?.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(lines: &[&str]) -> Vec<String> {
        let mut r = Reader::default();
        let mut out: Vec<String> = lines.iter().filter_map(|l| r.push(l, |ms| format!("t{ms}"))).collect();
        out.extend(r.finish());
        out
    }

    #[test]
    fn bloque_de_mojang_y_texto_simple() {
        let out = read(&[
            "Abriendo",
            r#"<log4j:Event logger="net.minecraft.Main" timestamp="17" level="WARN" thread="Render thread">"#,
            "  <log4j:Message><![CDATA[hola <mundo>",
            "dos]]></log4j:Message>",
            "</log4j:Event>",
            "fin",
        ]);
        assert_eq!(out, ["Abriendo", "[t17] [WARN] hola <mundo>\ndos", "fin"]);
    }

    #[test]
    fn error_con_detalle_y_bloque_cortado() {
        let out = read(&[
            r#"<log4j:Event logger="a" timestamp="1" level="ERROR" thread="main"><log4j:Message><![CDATA[mal]]></log4j:Message>"#,
            "<log4j:Throwable><![CDATA[java.lang.X",
            "  at y]]></log4j:Throwable>",
            "</log4j:Event>",
            r#"<log4j:Event logger="a""#,
        ]);
        assert_eq!(out, ["[t1] [ERROR] mal\njava.lang.X\n  at y", r#"<log4j:Event logger="a""#]);
    }
}
