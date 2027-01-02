package net.decatron.look;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.ZoneId;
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
    /** Cada cuánto se mira si el launcher dejó datos nuevos, y desde cuándo ya no se sabe cómo está el servidor. */
    static final long LOOK_EVERY = 5_000, OLD_AFTER = 5 * 60_000;
    private final Path folder;
    private final String source;
    private Design design;
    /** Lo leído de {@code live.json}, y lo mismo con la hora del próximo evento ya escrita. */
    private String read, live;
    private boolean old;
    private long looked, written;
    private final Path muted;
    private final Path song;
    private boolean silent;
    private final java.util.Map<String, java.util.Optional<Image>> images = new java.util.HashMap<>();

    private Look(Path folder, String name, int accent) {
        this.folder = folder; this.name = name; this.accent = accent;
        logo = image("logo.png"); background = image("background.png");
        source = Design.read(folder.resolve("design.json"));
        refresh(System.currentTimeMillis());
        muted = folder.resolve("muted");
        silent = Files.exists(muted);
        Path file = design == null || design.song() == null ? null : folder.resolve(design.song().src());
        song = file != null && ogg(file) ? file : null;
    }

    /** El archivo de la música, o {@code null} si la serie no tiene o no se pudo bajar. */
    public Path song() { return song; }

    /** La persona la silenció con el botón del menú. */
    public boolean silent() { return silent; }

    /** Se recuerda en la carpeta del aspecto; si no se puede escribir, vale hasta cerrar el juego. */
    public void silence(boolean yes) {
        silent = yes;
        try { if (yes) Files.write(muted, new byte[0]); else Files.deleteIfExists(muted); } catch (IOException | RuntimeException e) { /* solo por esta vez */ }
    }

    private static boolean ogg(Path file) {
        try (DataInputStream in = new DataInputStream(Files.newInputStream(file))) { return in.readInt() == 0x4F676753; } catch (IOException e) { return false; }
    }

    /** El diseño completo de las pantallas, con lo último de la serie; {@code null} si no tiene y se usa el aspecto sencillo. */
    public Design design() {
        long now = System.currentTimeMillis();
        if (now - looked >= LOOK_EVERY || now < looked) refresh(now);
        return design;
    }

    Design current() { return design; }

    /** El launcher reescribe {@code live.json} mientras el juego está abierto, y lo que falta para el próximo evento baja solo. El diseño solo se rehace si cambió algo que se ve. */
    void refresh(long now) {
        boolean first = looked == 0;
        looked = now;
        if (source == null) return;
        Path file = folder.resolve("live.json");
        long at;
        try { at = Files.getLastModifiedTime(file).toMillis(); } catch (IOException e) { at = 0; }
        if (at != written) read = Design.read(file);
        written = at;
        String text = Soon.write(read, now, ZoneId.systemDefault());
        boolean late = now - at > OLD_AFTER;
        if (!first && late == old && java.util.Objects.equals(text, live)) return;
        live = text; old = late;
        design = Design.parseSafe(source, live, old);
    }

    /** Una imagen de la carpeta; {@code null} si falta o no es un PNG de tamaño razonable. */
    public Image image(String file) { return image(folder.resolve(file)); }

    /** Igual, recordando la respuesta: se pregunta en cada cuadro. */
    public Image image(String file, boolean remember) {
        return remember ? images.computeIfAbsent(file, f -> java.util.Optional.ofNullable(image(f))).orElse(null) : image(file);
    }

    /** La letra en su grosor, o {@code null}. Los nombres vienen del diseño: solo letras y números. */
    public Path font(String font, boolean bold) {
        String n = font.replaceAll("[^A-Za-z0-9]", "");
        for (String w : bold ? new String[] {"700", "400"} : new String[] {"400", "700"}) {
            Path p = folder.resolve("fonts").resolve(n + "-" + w + ".ttf");
            if (!n.isEmpty() && Files.isRegularFile(p)) return p;
        }
        return null;
    }

    public static Look get() { return CURRENT; }

    static Look open(String folder) {
        if (folder == null || folder.isBlank()) return null;
        try {
            Path dir = Path.of(folder);
            Properties p = new Properties();
            try (Reader r = Files.newBufferedReader(dir.resolve("look.properties"), StandardCharsets.UTF_8)) { p.load(r); }
            String name = clean(p.getProperty("name", ""));
            return name.isEmpty() ? null : new Look(dir, name, Colors.parse(p.getProperty("accent")));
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
