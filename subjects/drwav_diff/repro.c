/* Four inputs on which the accepted Rust dr_wav and pinned C dr_wav disagree.
   cc repro.c PROVIDER.so -I DIR_WITH_dr_wav.h -o repro && ./repro */
#include <stdio.h>
#include <string.h>
#include "dr_wav.h"

static size_t hex(const char* s, unsigned char* out) {
    size_t n = 0; unsigned v;
    for (; *s; s++) if (*s != ' ') { sscanf(s, "%2x", &v); out[n++] = (unsigned char)v; s++; }
    return n;
}

int main(void) {
    static const struct { const char *what, *bytes; } in[] = {
        {"RIFF ending inside a chunk header's payload",
         "52494646 00000000 57415645 666d7420 12000000 00000200 001f0000 00000000"
         "0200 08000000 64617461 00000000 00000000 18000000"},
        {"AIFF whose SSND chunk declares zero bytes",
         "464f524d 0000002e 41494646 434f4d4d 00000012 00030000 00000018 4000ac00"
         "0000 00000000 53534e44 00000000 00000000 00000000"},
        {"LIST chunk cut off inside an entry",
         "52494646 00000000 57415645 666d7420 12000000 00000200 002b0000 00000000"
         "06001800 00006461 74610000 00004c49 53541000 0000494e 464f0000 00000000 0000"},
        {"big-endian IMA ADPCM with an empty data chunk",
         "52494658 00000000 57415645 666d7420 00000014 00110001 00000011 00000000"
         "00010004 00000000 66616374 00000004 00000004 00000000 00000000 64617461 00000000 00000000"},
    };
    for (unsigned i = 0; i < sizeof in / sizeof *in; i++) {
        unsigned char data[512]; drwav_int16 pcm[64] = {0}; drwav w;
        size_t n = hex(in[i].bytes, data);
        memset(&w, 0, sizeof w);
        unsigned ok = drwav_init_memory_with_metadata(&w, data, n, 0, NULL);
        printf("%u. %s (%zu bytes): init=%u", i + 1, in[i].what, n, ok);
        if (ok) {
            printf(" metadata=%u", w.metadataCount);
            printf(" frames=%llu", (unsigned long long)drwav_read_pcm_frames_s16(&w, 8, pcm));
            drwav_uninit(&w);
        }
        putchar('\n');
    }
    return 0;
}
