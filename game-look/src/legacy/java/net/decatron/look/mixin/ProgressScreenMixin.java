package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.*;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

/** «Entrando al mundo…», un momento entre «Conectando» y «Cargando el terreno». */
@Mixin(ProgressScreen.class)
abstract class ProgressScreenMixin implements StatusSource, Stage.Sometimes {
    @Shadow private Component header;

    /** Sin texto es la que sale un instante al desconectarse. */
    @Override public boolean decatronLook$vanilla() { return header == null || Minecraft.getInstance().hasSingleplayerServer(); }
    @Override public Component decatronLook$status() { return header; }
}
