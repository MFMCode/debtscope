plugins {
    alias(libs.plugins.kotlin.jvm)
}

dependencies {
    implementation("org.slf4j:slf4j-api:2.0.9")
    implementation(libs.okhttp)
    implementation(libs.guava)
    api("com.fasterxml.jackson.core:jackson-core:2.+")
    runtimeOnly("com.private:lib:1.0") // user:SENTINELTOKEN123 no es una URL
    testImplementation(libs.junit.jupiter)
    implementation(libs.not.in.the.catalog)
    implementation("org.example:dyn:${someVersion}")
    implementation(libs.bundles.everything)
}
