package net.decatron.gate;

import java.nio.file.Path;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.loading.FMLPaths;

/** La anotación solo la registra: el trabajo empieza en DedicatedServerMixin. */
@Mod("decatron_gate")
public final class Platform {
    static final String LOADER = "forge";
    static Path config() { return FMLPaths.CONFIGDIR.get(); }
}
