package net.decatron.gate;

import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import java.util.UUID;

/**
 * Quién puede entrar, tal como lo dijo Decatron. «passes»: de ellos, quién pulsó «Jugar» en el launcher; null si Decatron no lo manda.
 * «messages»: los textos que escribió el streamer (noPass, notMember, inactive, removed); los que falten salen de fábrica.
 * Se guarda en disco por si Decatron no responde.
 */
public record GateList(String series, String code, boolean active, int pollSeconds, Set<UUID> players, Set<UUID> passes, Map<String, String> messages) {
    public static final String FILE = "decatron-gate-list.json";

    public GateList { players = Set.copyOf(players); passes = passes == null ? null : Set.copyOf(passes); messages = Map.copyOf(messages); }

    /** Entró con «Jugar» del launcher. */
    boolean hasPass(UUID id) { return passes == null || passes.contains(id); }

    /** Lo mismo, sin contar los pases ni los textos: no son noticia. */
    boolean sameAs(GateList o) {
        return o != null && series.equals(o.series) && java.util.Objects.equals(code, o.code) && active == o.active && players.equals(o.players);
    }

    /** Lanza JsonParseException si la respuesta no es la esperada: una lista a medias no vale. */
    public static GateList parse(String json) {
        try {
            JsonObject o = JsonParser.parseString(json).getAsJsonObject();
            JsonElement code = o.get("code");
            int poll = o.has("pollSeconds") ? o.get("pollSeconds").getAsInt() : 20;
            return new GateList(o.get("series").getAsString(), code == null || code.isJsonNull() ? null : code.getAsString(),
                    o.get("active").getAsBoolean(), Math.max(10, Math.min(300, poll)), ids(o, "players"), o.has("passes") ? ids(o, "passes") : null, texts(o.get("messages")));
        } catch (RuntimeException e) {
            throw new JsonParseException("Respuesta inesperada", e);
        }
    }

    private static Set<UUID> ids(JsonObject o, String field) {
        Set<UUID> out = new HashSet<>();
        for (JsonElement e : o.getAsJsonArray(field)) out.add(uuid(e.getAsString()));
        return out;
    }

    /** Un texto raro no puede dejar al servidor sin lista: se ignora y sale el de fábrica. */
    private static Map<String, String> texts(JsonElement e) {
        Map<String, String> out = new HashMap<>();
        if (e != null && e.isJsonObject()) e.getAsJsonObject().entrySet().forEach(x -> {
            if (x.getValue().isJsonPrimitive() && !x.getValue().getAsString().isBlank() && x.getValue().getAsString().length() <= 2000) out.put(x.getKey(), x.getValue().getAsString());
        });
        return out;
    }

    static UUID uuid(String s) {
        String h = s.replace("-", "");
        if (!h.matches("[0-9a-fA-F]{32}")) throw new IllegalArgumentException("uuid");
        return new UUID(Long.parseUnsignedLong(h.substring(0, 16), 16), Long.parseUnsignedLong(h.substring(16), 16));
    }

    static String print(String key) {
        try { return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(key.getBytes(StandardCharsets.UTF_8))); }
        catch (NoSuchAlgorithmException e) { throw new IllegalStateException(e); }
    }

    /** La copia lleva la huella de la clave: la lista de otra serie no sirve. */
    void save(Path dir, String key) throws IOException {
        JsonObject o = new JsonObject();
        o.addProperty("key", print(key));
        o.addProperty("series", series);
        o.addProperty("code", code);
        o.addProperty("active", active);
        o.addProperty("pollSeconds", pollSeconds);
        o.add("players", array(players));
        if (passes != null) o.add("passes", array(passes));
        JsonObject own = new JsonObject();
        messages.forEach(own::addProperty);
        o.add("messages", own);
        Path tmp = dir.resolve(FILE + ".tmp");
        Files.writeString(tmp, new Gson().toJson(o), StandardCharsets.UTF_8);
        Files.move(tmp, dir.resolve(FILE), StandardCopyOption.REPLACE_EXISTING);
    }

    private static JsonArray array(Set<UUID> ids) {
        JsonArray a = new JsonArray();
        ids.stream().map(UUID::toString).sorted().forEach(a::add);
        return a;
    }

    static GateList load(Path dir, String key) {
        try {
            String json = Files.readString(dir.resolve(FILE), StandardCharsets.UTF_8);
            return print(key).equals(JsonParser.parseString(json).getAsJsonObject().get("key").getAsString()) ? parse(json) : null;
        } catch (IOException | RuntimeException e) { return null; }
    }
}
