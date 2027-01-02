package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenServerBuildInfo;
import java.time.Instant;
import java.util.Optional;
import java.util.OptionalInt;
import net.kyori.adventure.key.Key;

public final class RzmcBuildInfo extends GenServerBuildInfo {
    @Override
    public Key brandId() {
        return Key.key("rzmc", "rzmc");
    }

    @Override
    public boolean isBrandCompatible(Key brand) {
        return brand.equals(brandId()) || brand.equals(BRAND_PAPER_ID);
    }

    @Override
    public String brandName() {
        return "Rzmc";
    }

    @Override
    public String minecraftVersionId() {
        return Natives.serverString(2);
    }

    @Override
    public String minecraftVersionName() {
        return Natives.serverString(2);
    }

    @Override
    public OptionalInt buildNumber() {
        return OptionalInt.empty();
    }

    @Override
    public Instant buildTime() {
        return Instant.EPOCH;
    }

    @Override
    public Optional<String> gitBranch() {
        return Optional.empty();
    }

    @Override
    public Optional<String> gitCommit() {
        return Optional.empty();
    }

    @Override
    public String asString(StringRepresentation representation) {
        return "Rzmc " + minecraftVersionName();
    }
}
