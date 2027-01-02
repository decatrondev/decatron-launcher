package net.decatron.look;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.temporal.ChronoUnit;
import java.util.Locale;

/**
 * El próximo evento de la serie, escrito en la hora de este equipo. Decatron manda cuándo empieza y termina cada uno ({@code event} en
 * {@code live.json}); aquí se elige el que toca y se dice cuánto falta. El panel lo muestra igual: soon en game/model.ts, en el repositorio del bot.
 */
final class Soon {
    private static final Locale ES = Locale.forLanguageTag("es"), EN = Locale.ENGLISH;

    private Soon() {}

    /** Los datos en vivo con {@code event} ya escrito en dos renglones, título y cuándo; sin {@code event} si no queda ninguno. Lo que no se entiende sigue igual. */
    static String write(String live, long now, ZoneId zone) {
        if (live == null || !live.contains("\"event\"")) return live;
        try {
            JsonObject all = JsonParser.parseString(live).getAsJsonObject();
            JsonElement list = all.remove("event");
            if (list != null && list.isJsonArray()) for (JsonElement e : list.getAsJsonArray()) {
                long at, end;
                JsonObject event;
                try {
                    event = e.getAsJsonObject();
                    at = Instant.parse(event.get("at").getAsString()).toEpochMilli();
                    end = Instant.parse(event.get("end").getAsString()).toEpochMilli();
                } catch (RuntimeException bad) { continue; }
                if (end <= now || !event.has("text")) continue;
                JsonObject when = new JsonObject(), words = new JsonObject(), title = new JsonObject();
                words.addProperty("es", when(at, now, zone, true));
                words.addProperty("en", when(at, now, zone, false));
                when.add("text", words);
                title.add("text", event.get("text"));
                JsonArray lines = new JsonArray();
                lines.add(title);
                lines.add(when);
                all.add("event", lines);
                break;
            }
            return all.toString();
        } catch (RuntimeException | StackOverflowError e) { return live; }
    }

    /** «En curso», «Hoy, 20:00 · en 25 min», «Mañana, 20:00» o «Sábado 9 de enero, 20:00». */
    static String when(long at, long now, ZoneId zone, boolean es) {
        if (at <= now) return es ? "En curso" : "Happening now";
        ZonedDateTime start = Instant.ofEpochMilli(at).atZone(zone);
        long days = ChronoUnit.DAYS.between(Instant.ofEpochMilli(now).atZone(zone).toLocalDate(), start.toLocalDate());
        String hour = start.format(DateTimeFormatter.ofPattern(es ? "H:mm" : "h:mm a", es ? ES : EN));
        String day = days == 0 ? es ? "Hoy" : "Today" : days == 1 ? es ? "Mañana" : "Tomorrow"
            : start.format(DateTimeFormatter.ofPattern(es ? "EEEE d 'de' MMMM" : "EEEE, MMMM d", es ? ES : EN));
        String text = day.substring(0, 1).toUpperCase(ES) + day.substring(1) + ", " + hour;
        long minutes = Math.max(1, Math.round((at - now) / 60_000.0));
        if (minutes < 60) return text + (es ? " · en " : " · in ") + minutes + " min";
        return minutes < 12 * 60 ? text + (es ? " · en " : " · in ") + Math.round(minutes / 60.0) + " h" : text;
    }
}
