/* total_out after inflateSync: zlib keeps counting from the value before the sync. */
#include <stdio.h>
#include <string.h>
#include <zlib.h>

int main(void) {
    unsigned char src[1000], comp[4096], out[4096];
    for (int i = 0; i < 1000; i++) src[i] = (unsigned char)(i * 7 % 251);

    z_stream d; memset(&d, 0, sizeof d);
    deflateInit(&d, 6);
    d.next_out = comp; d.avail_out = sizeof comp;
    d.next_in = src; d.avail_in = 500;
    deflate(&d, Z_FULL_FLUSH);                 /* a sync point after the first 500 bytes */
    d.next_in = src + 500; d.avail_in = 500;
    deflate(&d, Z_FINISH);
    unsigned clen = (unsigned)d.total_out;
    deflateEnd(&d);

    z_stream s; memset(&s, 0, sizeof s);
    inflateInit(&s);
    s.next_in = comp; s.avail_in = clen;
    s.next_out = out; s.avail_out = 100;       /* take only 100 bytes of the first part */
    int r1 = inflate(&s, Z_NO_FLUSH);
    printf("%s: after first inflate ret %d total_out %lu\n", zlibVersion(), r1, s.total_out);
    int r2 = inflateSync(&s);                  /* skip to the sync point */
    printf("%s: inflateSync ret %d total_out %lu\n", zlibVersion(), r2, s.total_out);
    s.next_out = out; s.avail_out = sizeof out;
    int r3 = inflate(&s, Z_NO_FLUSH);
    unsigned long made = sizeof out - s.avail_out;
    printf("%s: after second inflate ret %d wrote %lu total_out %lu (expected %lu)\n",
           zlibVersion(), r3, made, s.total_out, 100 + made);
    inflateEnd(&s);
    return 0;
}
