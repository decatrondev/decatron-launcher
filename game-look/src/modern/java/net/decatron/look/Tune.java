package net.decatron.look;

import net.minecraft.client.resources.sounds.AbstractTickableSoundInstance;
import net.minecraft.client.resources.sounds.Sound;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.client.sounds.WeighedSoundEvents;
import net.minecraft.resources.Identifier;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.sounds.SoundSource;
import net.minecraft.util.valueproviders.ConstantFloat;

/** La canción, como una música más del juego. El volumen lo lleva {@link Music}. */
final class Tune extends AbstractTickableSoundInstance {
    private static final Identifier ID = Identifier.fromNamespaceAndPath(Music.SPACE, "music");
    private final float loud;

    Tune(float loud) {
        super(SoundEvent.createVariableRangeEvent(ID), SoundSource.MUSIC, SoundInstance.createUnseededRandom());
        this.loud = loud;
        looping = true; relative = true; attenuation = Attenuation.NONE;
    }

    @Override public boolean resolveAndSelectSound(SoundManager m) {
        sound = new Sound(ID, ConstantFloat.of(1), ConstantFloat.of(1), 1, Sound.Type.FILE, true, false, 16);
        soundEvent = new WeighedSoundEvents(null);
        return true;
    }

    @Override public float getVolume() { return loud * Music.gain(); }
    @Override public float getPitch() { return 1; }
    @Override public boolean canStartSilent() { return true; }
    @Override public void tick() {}
}
