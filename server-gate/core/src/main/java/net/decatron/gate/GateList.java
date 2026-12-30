package net.decatron.gate;

import com.google.gson.Gson;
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
import java.util.Set;
import java.util.UUID;

/** Quién puede entrar, tal como lo dijo Decatron. Se guarda en disco por si Decatron no responde. */
public record GateList(String series, String code, boolean active, int pollSeconds, Set<UUID> players) {
    public static final String FILE = "decatron-gate-list.json";

    public GateList { players = Set.copyOf(players); }

    /** Lanza JsonParseException si la respuesta no es la esperada: una lista a medias no vale. */
    public static GateList parse(String json) {
        try {
            JsonObject o = JsonParser.parseString(json).getAsJsonObject();
            Set<UUID> players = new HashSet<>();
            for (JsonElement e : o.getAsJsonArray("players")) players.add(uuid(e.getAsString()));
            JsonElement code = o.get("code");
            int poll = o.has("pollSeconds") ? o.get("pollSeconds").getAsInt() : 20;
            return new GateList(o.get("series").getAsString(), code == null || code.isJsonNull() ? null : code.getAsString(),
                    o.get("active").getAsBoolean(), Math.max(10, Math.min(300, poll)), players);
        } catch (RuntimeException e) {
            throw new JsonParseException("Respuesta inesperada", e);
        }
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
        com.google.gson.JsonArray a = new com.google.gson.JsonArray();
        players.stream().map(UUID::toString).sorted().forEach(a::add);
        o.add("players", a);
        Path tmp = dir.resolve(FILE + ".tmp");
        Files.writeString(tmp, new Gson().toJson(o), StandardCharsets.UTF_8);
        Files.move(tmp, dir.resolve(FILE), StandardCopyOption.REPLACE_EXISTING);
    }

    static GateList load(Path dir, String key) {
        try {
            String json = Files.readString(dir.resolve(FILE), StandardCharsets.UTF_8);
            return print(key).equals(JsonParser.parseString(json).getAsJsonObject().get("key").getAsString()) ? parse(json) : null;
        } catch (IOException | RuntimeException e) { return null; }
    }
}
