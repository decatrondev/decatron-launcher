package net.decatron.look;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumMap;
import java.util.EnumSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * El diseño de las pantallas ({@code design.json}), sobre un lienzo de 1920×1080. Son solo datos: aquí se leen y se
 * limitan, y nada de lo que escribe el streamer se ejecuta ni sale de la carpeta. Lo que el juego necesita mostrar
 * ({@link #required}) se agrega si el diseño no lo trae.
 */
public final class Design {
    public static final int WIDTH = 1920, HEIGHT = 1080;
    private static final int MAX_BYTES = 256 * 1024, MAX_PARTS = 60, MAX_LAYERS = 6, MAX_TEXT = 400, MAX_LINES = 12;

    public enum Scene { LOADING, CONNECTING, MENU, PAUSE, DISCONNECTED }
    public enum Type { TEXT, IMAGE, BUTTON, BAR, PANEL, SOCIAL, MOJANG }
    public enum Move { NONE, ZOOM, PARALLAX }
    public enum Style { FILL, BLOCK, LINE }
    public enum Anim { NONE, FADE, SLIDE }
    public enum Align { LEFT, CENTER, RIGHT }

    /** Una capa del fondo; con profundidad, se mueve con el ratón hasta ese número de puntos. */
    public record Layer(String src, int x, int y, int w, int h, float depth) {}

    public record Back(int color, List<Layer> layers, float shade, Move move, Motion.Particles particles) {}

    /** Un texto en uno o más idiomas. */
    public record Words(Map<String, String> byLang) {
        public static final Words NONE = new Words(Map.of());
        public boolean isEmpty() { return byLang.isEmpty(); }

        /** {@code {name}} es el nombre de la serie y {@code {NAME}}, en mayúsculas. */
        public String get(String lang, String name) {
            if (byLang.isEmpty()) return "";
            String l = lang.length() > 2 ? lang.substring(0, 2) : lang;
            String s = byLang.containsKey(l) ? byLang.get(l) : byLang.containsKey("en") ? byLang.get("en") : byLang.values().iterator().next();
            return s.replace("{name}", name).replace("{NAME}", name.toUpperCase(Locale.ROOT));
        }
    }

    /** Un renglón de un panel, o un enlace de redes (con {@code url}). */
    public record Item(Words text, float size, int color, boolean bold, String url) {}

    /** Una parte del lienzo. {@code bind}: dato que pone el juego (estado, motivo, versión); los de la serie ya vienen puestos. {@code act}: qué hace el botón. */
    public record Part(Type type, int x, int y, int w, int h, Anim anim, Words text, String bind, String font, boolean bold,
                       float size, int color, Align align, boolean shadow, int fill, int line, float radius, Style style, String act,
                       String src, int frames, int columns, int frameMs, List<Item> items) {}

    public record Page(Back back, List<Part> parts) {}

    /** La canción de la serie, su volumen (0 a 1) y en qué pantallas suena. La carga no está: el juego enciende el sonido al terminarla. */
    public record Song(String src, float volume, Set<Scene> scenes) {}

    private final Map<Scene, Page> pages;
    private final Song song;

    private Design(Map<Scene, Page> pages, Song song) { this.pages = pages; this.song = song; }

    /** {@code null} si la serie no tiene música. */
    public Song song() { return song; }

    /** {@code null} si el diseño no trae esa pantalla: se ve la de Minecraft. */
    public Page page(Scene s) { return pages.get(s); }

    /** {@code null} si no hay diseño o no se puede leer. */
    public static Design open(Path folder) { return parseSafe(read(folder.resolve("design.json")), null, false); }

    /** El texto de un archivo pequeño, o {@code null}. */
    static String read(Path file) {
        try {
            return !Files.isRegularFile(file) || Files.size(file) > MAX_BYTES ? null : new String(Files.readAllBytes(file), StandardCharsets.UTF_8);
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    /** {@code live}: los datos en vivo de la serie ({@code live.json}), o {@code null}. {@code old}: ya no se sabe cómo está el servidor. */
    static Design parseSafe(String json, String live, boolean old) {
        if (json == null) return null;
        JsonObject data = new JsonObject();
        try {
            if (live != null) data = JsonParser.parseString(live).getAsJsonObject();
            if (old) data.remove("server");
        } catch (RuntimeException | StackOverflowError e) { data = new JsonObject(); }
        try { return parse(json, data); } catch (RuntimeException | StackOverflowError e) { return null; }
    }

    static Design parse(String json) { return parse(json, new JsonObject()); }

    static Design parse(String json, JsonObject live) {
        JsonObject root = JsonParser.parseString(json).getAsJsonObject();
        if (num(root, "v", 0, 0, 99) != 1) return null;
        JsonObject common = object(root, "background"), screens = object(root, "screens");
        Map<Scene, Page> pages = new EnumMap<>(Scene.class);
        Song song = song(object(root, "music"));
        for (Scene s : Scene.values()) {
            JsonElement e = screens.get(s.name().toLowerCase(Locale.ROOT));
            if (e == null || !e.isJsonObject()) continue;
            JsonObject o = e.getAsJsonObject();
            List<Part> parts = new ArrayList<>();
            for (JsonElement p : array(o, "parts", MAX_PARTS)) {
                Part part = p.isJsonObject() ? part(live(p.getAsJsonObject(), live)) : null;
                // El botón de la música, solo si hay música
                if (part != null && (song != null || !part.act.equals("music"))) parts.add(part);
            }
            required(s, parts, song);
            pages.put(s, new Page(back(common, object(o, "background")), List.copyOf(parts)));
        }
        return pages.isEmpty() ? null : new Design(pages, song);
    }

    private static Song song(JsonObject o) {
        String src = string(o, "src", "", 100);
        if (!src.matches("[a-z0-9][a-z0-9_-]{0,80}\\.ogg")) return null;
        Set<Scene> scenes = EnumSet.noneOf(Scene.class);
        for (JsonElement e : array(o, "screens", 10)) {
            for (Scene s : Scene.values()) if (s != Scene.LOADING && e.isJsonPrimitive() && s.name().equalsIgnoreCase(e.getAsString())) scenes.add(s);
        }
        return new Song(src, num(o, "volume", 60, 0, 100) / 100, Collections.unmodifiableSet(scenes));
    }

    private static Back back(JsonObject common, JsonObject own) {
        List<Layer> layers = new ArrayList<>();
        for (JsonElement e : array(own.has("layers") && !own.get("layers").isJsonNull() ? own : common, "layers", MAX_LAYERS)) {
            if (!e.isJsonObject()) continue;
            JsonObject l = e.getAsJsonObject();
            String src = file(l, "src");
            if (src != null) layers.add(new Layer(src, (int) num(l, "x", 0, -WIDTH, WIDTH), (int) num(l, "y", 0, -HEIGHT, HEIGHT),
                (int) num(l, "w", WIDTH, 1, 2 * WIDTH), (int) num(l, "h", HEIGHT, 1, 2 * HEIGHT), num(l, "depth", 0, 0, 200)));
        }
        return new Back(color(own, "color", color(common, "color", 0x101318)), List.copyOf(layers), num(own, "shade", 0, 0, 90) / 100,
            pick(own, "move", Move.NONE), pick(own, "particles", Motion.Particles.NONE));
    }

    /**
     * Una parte con los datos de la serie ya puestos: el recuadro conserva su encabezado y el estilo de cada renglón. {@code null} si no hay
     * nada que mostrar. El texto del servidor, sin dato, deja lo que escribió el streamer. Lo mismo hacen SeriesGameLive.cs y model.ts en el bot.
     */
    private static JsonObject live(JsonObject o, JsonObject live) {
        String bind = string(o, "bind", "", 20);
        Type type = pick(o, "type", Type.class);
        boolean panel = type == Type.PANEL && (bind.equals("news") || bind.equals("rules") || bind.equals("event"));
        if (!panel && !(type == Type.TEXT && bind.equals("server")) && !(type == Type.SOCIAL && bind.equals("links"))) return o;
        List<JsonObject> lines = new ArrayList<>();
        for (JsonElement e : array(live, bind, MAX_LINES)) if (e.isJsonObject()) lines.add(e.getAsJsonObject());
        JsonObject out = o.deepCopy();
        out.remove("bind");
        if (type == Type.TEXT) {
            if (!lines.isEmpty()) out.add("text", lines.get(0).get("text"));
            return out;
        }
        if (lines.isEmpty()) return null;
        JsonArray items = new JsonArray();
        List<JsonElement> own = panel ? array(o, "items", MAX_LINES) : List.of();
        own = own.stream().filter(JsonElement::isJsonObject).toList();
        if (!own.isEmpty() && words(own.get(0).getAsJsonObject(), "text").byLang().values().stream().anyMatch(t -> !t.isBlank())) items.add(own.get(0));
        for (int i = 0; i < lines.size(); i++) {
            JsonObject line = own.isEmpty() ? new JsonObject() : own.get(Math.min(i + 1, own.size() - 1)).getAsJsonObject().deepCopy();
            line.add("text", lines.get(i).get("text"));
            if (!panel) line.add("url", lines.get(i).get("url"));
            items.add(line);
        }
        out.add("items", items);
        return out;
    }

    private static Part part(JsonObject o) {
        if (o == null) return null;
        Type type = pick(o, "type", Type.class);
        if (type == null || o.has("on") && !bool(o, "on", true)) return null;
        String src = file(o, "src");
        if (type == Type.IMAGE && src == null) return null;
        List<Item> items = new ArrayList<>();
        for (JsonElement e : array(o, "items", MAX_LINES)) {
            if (!e.isJsonObject()) continue;
            JsonObject i = e.getAsJsonObject();
            String url = string(i, "url", "", 300);
            if (type == Type.SOCIAL && !url.matches("https://[^\\s\"<>\\\\]+")) continue;
            items.add(new Item(words(i, "text"), num(i, "size", 26, 8, 300), color(i, "color", 0xFFFFFF), bool(i, "bold", false), url));
        }
        if ((type == Type.PANEL || type == Type.SOCIAL) && items.isEmpty()) return null;
        int w = (int) num(o, "w", 200, 20, WIDTH), h = (int) num(o, "h", 60, 10, HEIGHT);
        // Ninguna parte queda fuera de la pantalla
        int x = (int) num(o, "x", 0, -w / 2f, WIDTH - w / 2f), y = (int) num(o, "y", 0, 0, HEIGHT - Math.min(h, 40));
        int fill = color(o, "fill", type == Type.BAR ? 0xFFFFFF : 0x0D1224);
        int frames = (int) num(o, "frames", 1, 1, 400);
        return new Part(type, x, y, w, h, pick(o, "anim", Anim.NONE), words(o, "text"), string(o, "bind", "", 20), string(o, "font", "Inter", 40),
            bool(o, "bold", false), num(o, "size", 36, 8, 400), color(o, "color", 0xFFFFFF), pick(o, "align", Align.LEFT), bool(o, "shadow", type == Type.TEXT),
            fill, color(o, "line", 0xFFFFFF), num(o, "radius", 0, 0, 200), pick(o, "style", Style.FILL), string(o, "act", "", 20),
            src, frames, (int) num(o, "columns", frames, 1, frames), (int) num(o, "frameMs", 100, 20, 5000), List.copyOf(items));
    }

    /** Lo que el juego no puede dejar de mostrar. Lo demás que falte queda en «Más». */
    private static void required(Scene s, List<Part> parts, Song song) {
        switch (s) {
            case LOADING -> {
                if (parts.stream().noneMatch(p -> p.type == Type.MOJANG)) parts.add(text(Type.MOJANG, "", 700, 900, 520, 130));
                if (parts.stream().noneMatch(p -> p.type == Type.BAR)) parts.add(text(Type.BAR, "", 460, 860, 1000, 20));
            }
            case CONNECTING -> bound(parts, "status", 460, 760, 1000, 60);
            case MENU -> {
                bound(parts, "version", 24, 1020, 900, 44);
                if (song != null && parts.stream().noneMatch(p -> p.act.equals("music"))) {
                    parts.add(new Part(Type.BUTTON, 1640, 24, 256, 52, Anim.NONE, Words.NONE, "", "Inter", false, 26, 0xFFFFFF, Align.CENTER, false, 0x0D1224, 0xFFFFFF, 6, Style.FILL, "music", null, 1, 1, 100, List.of()));
                }
            }
            case DISCONNECTED -> bound(parts, "reason", 360, 480, 1200, 160);
            case PAUSE -> { }
        }
    }

    private static void bound(List<Part> parts, String bind, int x, int y, int w, int h) {
        if (parts.stream().noneMatch(p -> p.type == Type.TEXT && p.bind.equals(bind))) parts.add(text(Type.TEXT, bind, x, y, w, h));
    }

    private static Part text(Type t, String bind, int x, int y, int w, int h) {
        return new Part(t, x, y, w, h, Anim.NONE, Words.NONE, bind, "Inter", false, bind.equals("version") ? 26 : 38, 0xFFFFFF,
            bind.equals("version") ? Align.LEFT : Align.CENTER, true, 0xFFFFFF, 0xFFFFFF, 0, Style.FILL, "", null, 1, 1, 100, List.of());
    }

    // Lectura tolerante: lo que no sirve toma el valor de siempre

    private static JsonObject object(JsonObject o, String k) {
        JsonElement e = o.get(k);
        return e != null && e.isJsonObject() ? e.getAsJsonObject() : new JsonObject();
    }

    private static List<JsonElement> array(JsonObject o, String k, int max) {
        JsonElement e = o.get(k);
        if (e == null || !e.isJsonArray()) return Collections.emptyList();
        JsonArray a = e.getAsJsonArray();
        List<JsonElement> out = new ArrayList<>();
        for (int i = 0; i < a.size() && i < max; i++) out.add(a.get(i));
        return out;
    }

    private static float num(JsonObject o, String k, float def, float min, float max) {
        JsonElement e = o.get(k);
        if (e == null || !e.isJsonPrimitive() || !e.getAsJsonPrimitive().isNumber()) return def;
        float f = e.getAsFloat();
        return Float.isFinite(f) ? Math.max(min, Math.min(max, f)) : def;
    }

    private static boolean bool(JsonObject o, String k, boolean def) {
        JsonElement e = o.get(k);
        return e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isBoolean() ? e.getAsBoolean() : def;
    }

    private static String string(JsonObject o, String k, String def, int max) {
        JsonElement e = o.get(k);
        return e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isString() ? cut(e.getAsString(), max) : def;
    }

    private static int color(JsonObject o, String k, int def) {
        int c = Colors.parse(string(o, k, null, 7));
        return c < 0 ? def : c;
    }

    /** Solo un nombre de archivo PNG de la misma carpeta: nunca una ruta. */
    private static String file(JsonObject o, String k) {
        String s = string(o, k, "", 100);
        return s.matches("[a-z0-9][a-z0-9_-]{0,80}\\.png") ? s : null;
    }

    private static <E extends Enum<E>> E pick(JsonObject o, String k, E def) {
        E e = pick(o, k, def.getDeclaringClass());
        return e == null ? def : e;
    }

    private static <E extends Enum<E>> E pick(JsonObject o, String k, Class<E> of) {
        String s = string(o, k, "", 20);
        for (E e : of.getEnumConstants()) if (e.name().equalsIgnoreCase(s)) return e;
        return null;
    }

    private static Words words(JsonObject o, String k) {
        JsonElement e = o.get(k);
        Map<String, String> m = new TreeMap<>();
        if (e != null && e.isJsonObject()) {
            for (String lang : e.getAsJsonObject().keySet()) {
                String s = string(e.getAsJsonObject(), lang, null, MAX_TEXT);
                if (s != null && lang.matches("[a-z]{2}") && m.size() < 20) m.put(lang, s);
            }
        } else {
            String s = string(o, k, null, MAX_TEXT);
            if (s != null) m.put("en", s);
        }
        return m.isEmpty() ? Words.NONE : new Words(Collections.unmodifiableMap(m));
    }

    /** Sin códigos de color de Minecraft ni caracteres de control; los saltos de línea se quedan. */
    private static String cut(String s, int max) {
        StringBuilder b = new StringBuilder();
        s.codePoints().filter(c -> c == '\n' || c != '§' && !Character.isISOControl(c)).limit(max).forEach(b::appendCodePoint);
        return b.toString();
    }
}
