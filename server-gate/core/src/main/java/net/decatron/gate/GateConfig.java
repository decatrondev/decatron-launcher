package net.decatron.gate;

import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

/** config/decatron-gate.properties: la clave de la serie, el idioma de los mensajes y a qué servidor se pregunta. */
public record GateConfig(String key, String language, String url) {
    public static final String FILE = "decatron-gate.properties";

    /** Lee el archivo; si no existe, deja uno vacío con instrucciones. */
    public static GateConfig load(Path dir, Brand brand) throws IOException {
        Path file = dir.resolve(FILE);
        if (!Files.exists(file)) {
            Files.createDirectories(dir);
            Files.writeString(file, """
                    # %1$s Gate
                    # ES: pega aqui la clave de tu serie (panel de %1$s > Series > Juego y servidor > Puerta del servidor) y reinicia el servidor.
                    # EN: paste your series key here (%1$s dashboard > Series > Game and server > Server gate) and restart the server.
                    # No la compartas. / Do not share it.
                    key=
                    # es | en
                    language=es
                    """.formatted(brand.org()), StandardCharsets.UTF_8);
        }
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(file, StandardCharsets.UTF_8)) { p.load(r); }
        catch (IllegalArgumentException e) { throw new IOException("El archivo tiene un caracter que no se entiende", e); }
        String url = p.getProperty("url", "").trim();
        if (url.isEmpty()) url = brand.url();
        while (url.endsWith("/")) url = url.substring(0, url.length() - 1);
        // La clave nunca viaja sin cifrar, salvo a la propia maquina (pruebas)
        if (!url.startsWith("https://") && !url.matches("http://(localhost|127\\.0\\.0\\.1)(:\\d+)?")) throw new IOException("url tiene que empezar con https://");
        return new GateConfig(p.getProperty("key", "").trim(), "en".equalsIgnoreCase(p.getProperty("language", "").trim()) ? "en" : "es", url);
    }

    public boolean hasKey() { return !key.isEmpty(); }

    /** Sin la clave: esto puede terminar en un registro. */
    @Override public String toString() { return "GateConfig[language=" + language + ", url=" + url + ", key=" + (hasKey() ? "***" : "-") + "]"; }
}
