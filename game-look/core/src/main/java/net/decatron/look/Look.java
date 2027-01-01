package net.decatron.look;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

/**
 * El aspecto de la serie: lo deja el launcher en una carpeta y aquí solo se lee. Sin red.
 * Si falta o está mal, {@link #get()} da {@code null} y Minecraft se ve como siempre.
 */
public final class Look {
    public static final String PROPERTY = "decatron.look";
    private static final int MAX_NAME = 60, MAX_SIDE = 4096;
    private static final Look CURRENT = open(System.getProperty(PROPERTY));

    /** Una imagen PNG en disco y su tamaño. */
    public record Image(Path file, int width, int height) {}

    public final String name;
    /** Color de la serie, {@code 0xRRGGBB}; -1 si no tiene. */
    public final int accent;
    public final Image logo, background;

    private Look(String name, int accent, Image logo, Image background) {
        this.name = name; this.accent = accent; this.logo = logo; this.background = background;
    }

    public static Look get() { return CURRENT; }

    static Look open(String folder) {
        if (folder == null || folder.isBlank()) return null;
        try {
            Path dir = Path.of(folder);
            Properties p = new Properties();
            try (Reader r = Files.newBufferedReader(dir.resolve("look.properties"), StandardCharsets.UTF_8)) { p.load(r); }
            String name = clean(p.getProperty("name", ""));
            return name.isEmpty() ? null : new Look(name, Colors.parse(p.getProperty("accent")), image(dir.resolve("logo.png")), image(dir.resolve("background.png")));
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    /** Sin saltos ni códigos de color de Minecraft. */
    static String clean(String s) {
        StringBuilder b = new StringBuilder();
        s.codePoints().filter(c -> c != '§' && !Character.isISOControl(c)).limit(MAX_NAME).forEach(b::appendCodePoint);
        return b.toString().trim();
    }

    /** Solo mira la cabecera; {@code null} si no es un PNG de tamaño razonable. */
    static Image image(Path file) {
        try (DataInputStream in = new DataInputStream(Files.newInputStream(file))) {
            if (in.readLong() != 0x89504E470D0A1A0AL) return null;
            in.readInt();
            if (in.readInt() != 0x49484452) return null;
            int w = in.readInt(), h = in.readInt();
            return w > 0 && h > 0 && w <= MAX_SIDE && h <= MAX_SIDE ? new Image(file, w, h) : null;
        } catch (IOException e) {
            return null;
        }
    }

    /** Qué parte de la imagen se ve para llenar el hueco sin deformarla: u0, u1, v0, v1. */
    public static float[] cover(Image i, int width, int height) {
        float image = (float) i.width() / i.height(), space = (float) width / Math.max(1, height);
        if (image > space) { float m = (1 - space / image) / 2; return new float[] {m, 1 - m, 0, 1}; }
        float m = (1 - image / space) / 2;
        return new float[] {0, 1, m, 1 - m};
    }

    /** Ancho y alto con los que la imagen entra entera en un cuadrado. */
    public static int[] fit(Image i, int side) {
        float s = (float) side / Math.max(i.width(), i.height());
        return new int[] {Math.max(1, Math.round(i.width() * s)), Math.max(1, Math.round(i.height() * s))};
    }

    /** Cuánto oscurecer un fondo (0 a 1) según su brillo medio, para que se lean las letras blancas. */
    public static float shade(float brightness, boolean mainMenu) {
        float needed = brightness <= 0 ? 0 : 1 - .33f / brightness;
        return Math.min(.75f, Math.max(needed, mainMenu ? .35f : 0));
    }

    /** Título de la ventana: el de Minecraft y después la serie. */
    public String title(String original) { return original + " · " + name; }
}
