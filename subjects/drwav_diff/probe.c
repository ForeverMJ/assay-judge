/* Print everything a dr_wav caller can observe for each input in a pack file.
   Linked once against C and once against the candidate; equal behaviour gives equal text. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "dr_wav.h"

static unsigned long long fnv(const void* p, size_t n) {
    const unsigned char* b = p; unsigned long long h = 1469598103934665603ull;
    for (size_t i = 0; i < n; i++) h = (h ^ b[i]) * 1099511628211ull;
    return h;
}
static void text(const char* name, const void* p, size_t n) {
    if (!p) { printf(" %s=null", name); return; }
    printf(" %s=%zu:%016llx", name, n, fnv(p, n));
}
static void cstr(const char* name, const char* p) { text(name, p, p ? strlen(p) : 0); }

static void metadata(const drwav_metadata* m, unsigned n) {
    for (unsigned i = 0; i < n; i++, m++) {
        printf("meta %u type=%d", i, (int)m->type);
        switch (m->type) {
        case drwav_metadata_type_smpl: {
            const drwav_smpl* s = &m->data.smpl;
            text("head", s, 9 * 4); text("loops", s->pLoops, s->sampleLoopCount * sizeof(drwav_smpl_loop));
            text("extra", s->pSamplerSpecificData, s->samplerSpecificDataSizeInBytes); break; }
        case drwav_metadata_type_inst: text("inst", &m->data.inst, 7); break;
        case drwav_metadata_type_cue:
            printf(" n=%u", m->data.cue.cuePointCount);
            text("points", m->data.cue.pCuePoints, m->data.cue.cuePointCount * sizeof(drwav_cue_point)); break;
        case drwav_metadata_type_acid: text("acid", &m->data.acid, sizeof(drwav_acid)); break;
        case drwav_metadata_type_bext: {
            const drwav_bext* b = &m->data.bext;
            cstr("desc", b->pDescription); cstr("orig", b->pOriginatorName); cstr("ref", b->pOriginatorReference);
            text("date", b->pOriginationDate, 10); text("time", b->pOriginationTime, 8);
            printf(" tref=%llu ver=%u hist=%u", (unsigned long long)b->timeReference, b->version, b->codingHistorySize);
            cstr("history", b->pCodingHistory); text("umid", b->pUMID, 64);
            printf(" loud=%u,%u,%u,%u,%u", b->loudnessValue, b->loudnessRange, b->maxTruePeakLevel,
                   b->maxMomentaryLoudness, b->maxShortTermLoudness); break; }
        case drwav_metadata_type_list_label: case drwav_metadata_type_list_note:
            printf(" cue=%u len=%u", m->data.labelOrNote.cuePointId, m->data.labelOrNote.stringLength);
            cstr("s", m->data.labelOrNote.pString); break;
        case drwav_metadata_type_list_labelled_cue_region: {
            const drwav_list_labelled_cue_region* r = &m->data.labelledCueRegion;
            text("region", r, 20); printf(" len=%u", r->stringLength); cstr("s", r->pString); break; }
        case drwav_metadata_type_unknown:
            text("id", m->data.unknown.id, 4);
            printf(" where=%d", (int)m->data.unknown.chunkLocation);
            text("data", m->data.unknown.pData, m->data.unknown.dataSizeInBytes); break;
        default:
            printf(" len=%u", m->data.infoText.stringLength); cstr("s", m->data.infoText.pString);
        }
        putchar('\n');
    }
}

static void state(const char* at, const drwav* w) {
    printf("%s container=%d tag=%x/%x ch=%u rate=%u bits=%u frames=%llu data=%llu@%llu left=%llu cursor=%llu align=%u bps=%u valid=%u mask=%x metas=%u\n",
        at, (int)w->container, w->fmt.formatTag, w->translatedFormatTag, w->channels, w->sampleRate, w->bitsPerSample,
        (unsigned long long)w->totalPCMFrameCount, (unsigned long long)w->dataChunkDataSize, (unsigned long long)w->dataChunkDataPos,
        (unsigned long long)w->bytesRemaining, (unsigned long long)w->readCursorInPCMFrames, w->fmt.blockAlign,
        w->fmt.avgBytesPerSec, w->fmt.validBitsPerSample, w->fmt.channelMask, w->metadataCount);
}

enum { ROOM = 1 << 20 };
static unsigned char* room;
static void output(const char* name, unsigned long long got, size_t bytes) {
    printf("%s got=%llu used=%016llx rest=%016llx\n", name, got, fnv(room, bytes), fnv(room + bytes, 4096));
}

typedef struct { unsigned char* p; size_t size, cap, at; } sink;
static size_t put(void* u, const void* p, size_t n) {
    sink* s = u; if (s->at + n > s->cap) return 0;
    memcpy(s->p + s->at, p, n); s->at += n; if (s->at > s->size) s->size = s->at; return n;
}
static drwav_bool32 move(void* u, int off, drwav_seek_origin o) {
    sink* s = u; long long at = off + (o == DRWAV_SEEK_SET ? 0 : o == DRWAV_SEEK_CUR ? (long long)s->at : (long long)s->size);
    if (at < 0 || at > (long long)s->size) return 0;
    s->at = (size_t)at; return 1;
}

static void run(const unsigned char* data, size_t n, unsigned plan) {
    drwav w;
    memset(&w, 0, sizeof w);
    drwav_bool32 ok = plan & 1 ? drwav_init_memory(&w, data, n, NULL) : drwav_init_memory_with_metadata(&w, data, n, 0, NULL);
    printf("init %u\n", ok);
    if (!ok) return;
    state("open", &w);
    metadata(w.pMetadata, w.metadataCount);
    unsigned ch = w.channels ? w.channels : 1;
    static const unsigned steps[] = {1, 7, 64, 509, 3, 4096};
    unsigned long long total = w.totalPCMFrameCount;
    for (int pass = 0; pass < 6; pass++) {
        unsigned long long want = steps[(pass + plan) % 6], cap = (ROOM - 8192) / (ch * 8ull), got;
        if (want > cap) want = cap;
        if (pass == 3) { printf("seek %u\n", drwav_seek_to_pcm_frame(&w, total ? (plan * 7919ull) % (total + 2) : 0)); state("seek", &w); }
        memset(room, 0xA5, ROOM);
        switch ((pass + (plan >> 1)) % 4) {
        case 0: got = drwav_read_pcm_frames_s16(&w, want, (void*)room); output("s16", got, got * ch * 2); break;
        case 1: got = drwav_read_pcm_frames_f32(&w, want, (void*)room); output("f32", got, got * ch * 4); break;
        case 2: got = drwav_read_pcm_frames_s32(&w, want, (void*)room); output("s32", got, got * ch * 4); break;
        default: got = drwav_read_pcm_frames(&w, want, room); output("pcm", got, got * ch * (w.bitsPerSample / 8)); break;
        }
        state("read", &w);
    }
    if (!(plan & 1)) {                      /* write the parsed metadata back out */
        unsigned count = w.metadataCount;
        drwav_metadata* m = drwav_take_ownership_of_metadata(&w);
        static const drwav_container kinds[] = {drwav_container_riff, drwav_container_w64, drwav_container_rf64};
        drwav_data_format f = {kinds[plan % 3], DR_WAVE_FORMAT_PCM, 1 + plan % 2, 44100, 8 * (1 + plan % 4)};
        sink s = {calloc(1, ROOM), 0, ROOM, 0};
        drwav out;
        memset(&out, 0, sizeof out);
        printf("target %llu\n", (unsigned long long)drwav_target_write_size_bytes(&f, 33, m, count));
        ok = drwav_init_write_with_metadata(&out, &f, put, move, &s, NULL, m, count);
        printf("write-init %u\n", ok);
        if (ok) {
            for (int i = 0; i < 4096; i++) room[i] = (unsigned char)(i * 31);
            printf("wrote %llu\n", (unsigned long long)drwav_write_pcm_frames(&out, 33, room));
            printf("close %d\n", (int)drwav_uninit(&out));
        }
        drwav_free(m, NULL);                /* the caller keeps ownership of written metadata */
        text("file", s.p, s.size); putchar('\n');
        free(s.p);
    }
    printf("uninit %d\n", (int)drwav_uninit(&w));
}

int main(int argc, char** argv) {
    FILE* f = fopen(argv[1], "rb");
    unsigned first = argc > 2 ? (unsigned)atoi(argv[2]) : 0, head[2];
    room = malloc(ROOM);
    for (unsigned i = 0; fread(head, 4, 2, f) == 2; i++) {
        unsigned char* d = malloc(head[0] + 1);   /* exact size, so overreads can be caught by a sanitizer */
        if (fread(d, 1, head[0], f) != head[0]) return 2;
        if (i >= first) { printf("case %u\n", i); fflush(stdout); run(d, head[0], head[1]); fflush(stdout); }
        free(d);
    }
    return 0;
}
