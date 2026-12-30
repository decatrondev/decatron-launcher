package net.decatron.gate;

import java.io.IOException;
import java.io.InputStream;
import java.util.Properties;

/** Nombres de la marca: salen de brand.json al compilar. */
public record Brand(String launcher, String org, String url, String version) {
    public static Brand read() {
        Properties p = new Properties();
        try (InputStream in = Brand.class.getResourceAsStream("/decatron-gate-brand.properties")) { p.load(in); }
        catch (IOException e) { throw new IllegalStateException(e); }
        return new Brand(p.getProperty("launcher"), p.getProperty("org"), p.getProperty("url"), p.getProperty("version"));
    }
}
