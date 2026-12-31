package net.decatron.gate;

import java.nio.file.Path;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;

/** La anotación solo la registra: el trabajo empieza en DedicatedServerMixin. */
@Mod("decatron_gate")
public final class Platform {
    static final String LOADER = "neoforge";
    static Path config() { return FMLPaths.CONFIGDIR.get(); }
}
