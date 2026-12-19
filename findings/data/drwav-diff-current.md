# Judge audit: dr_wav migration gate, revision 26f3ad1

**Detection rate: 156/281 (55.5%).** The judges accepted 125 distinct changed binaries.

A survivor is a changed binary the judges accepted. Some survivors behave the same as the original for every valid input, so the rate is a lower bound until each one is triaged.

| Outcome | Mutants |
|---|---:|
| Rejected by a judge | 149 |
| Timed out, counted as rejected | 7 |
| Accepted | 125 |
| Compiled to the original binary, excluded | 0 |
| Did not compile, excluded | 0 |

Source SHA-256 `709b38af273600f381bfb5405ef53e42317797d731b3d3feb94415adac5f7111`. 281 mutants generated, 281 tested, seed 0.

## Judges

- **differential** rejected 156 distinct mutants

## Functions where no change was noticed

| Function | Distinct mutants accepted |
|---|---:|
| `write_frames` | 12 |
| `write_header` | 6 |
| `raw` | 5 |
| `drwav_seek_to_pcm_frame` | 4 |
| `pre_write` | 4 |
| `n32` | 3 |
| `drwav_read_raw` | 3 |
| `mem_write` | 3 |
| `file_writer` | 3 |
| `fmt` | 2 |
| `drwav_init_with_metadata` | 2 |
| `swap` | 2 |
| `mem_writer` | 2 |
| `drwav_uninit` | 2 |
| `all` | 2 |
| `grow` | 1 |
| `bpf` | 1 |
| `start` | 1 |
| `get` | 1 |
| `mem_seek` | 1 |
| `wide` | 1 |
| `file_reader` | 1 |
| `drwav_read_pcm_frames_le` | 1 |
| `drwav_init_memory_write_sequential` | 1 |
| `drwav_init_memory_write_sequential_pcm_frames` | 1 |

## Functions with some survivors

| Function | Rejected | Tested |
|---|---:|---:|
| `init_reader` | 21 | 42 |
| `decode` | 1 | 9 |
| `materialize` | 25 | 32 |
| `extra` | 7 | 13 |
| `fill_ima` | 2 | 7 |
| `meta_kind` | 6 | 10 |
| `adpcm` | 2 | 6 |
| `collect_meta` | 7 | 9 |
| `aiff_rate` | 3 | 5 |
| `fixed` | 4 | 5 |

## Survivors

| Line | Function | Change |
|---:|---|---|
| 174 | `grow` | `!p.is_null() && !q.is_null()` → `!(!p.is_null() && !q.is_null())` |
| 248 | `n32` | `1` → `0` |
| 248 | `n32` | `16` → `17` |
| 252 | `n32` | `1` → `2` |
| 282 | `bpf` | `0` → `1` |
| 301 | `start` | `&&` → `\|\|` |
| 311 | `get` | `0` → `1` |
| 350 | `fmt` | `+=` → `-=` |
| 350 | `fmt` | `self.pos+=left;` → `(deleted)` |
| 378 | `meta_kind` | `4` → `3` |
| 378 | `meta_kind` | `24` → `23` |
| 380 | `meta_kind` | `602` → `601` |
| 387 | `meta_kind` | `20` → `19` |
| 401 | `collect_meta` | `0` → `1` |
| 402 | `collect_meta` | `>=` → `>` |
| 441 | `extra` | `..` → `..=` |
| 442 | `extra` | `1` → `2` |
| 442 | `extra` | `1` → `2` |
| 444 | `extra` | `128` → `129` |
| 444 | `extra` | `4` → `3` |
| 446 | `extra` | `1` → `2` |
| 454 | `materialize` | `\|\|` → `&&` |
| 454 | `materialize` | `>` → `>=` |
| 459 | `materialize` | `ptr::write_bytes(p,0,meta.len());` → `(deleted)` |
| 478 | `materialize` | `1` → `2` |
| 484 | `materialize` | `8` → `9` |
| 492 | `materialize` | `false` → `true` |
| 496 | `materialize` | `1` → `2` |
| 530 | `aiff_rate` | `63` → `64` |
| 531 | `aiff_rate` | `0` → `1` |
| 555 | `init_reader` | `80` → `81` |
| 555 | `init_reader` | `80` → `79` |
| 562 | `init_reader` | `18` → `19` |
| 564 | `init_reader` | `\|\|` → `&&` |
| 567 | `init_reader` | `0` → `1` |
| 570 | `init_reader` | `24` → `25` |
| 606 | `init_reader` | `8` → `7` |
| 620 | `init_reader` | `..` → `..=` |
| 624 | `init_reader` | `==` → `!=` |
| 635 | `init_reader` | `8` → `9` |
| 636 | `init_reader` | `6` → `7` |
| 636 | `init_reader` | `6` → `5` |
| 636 | `init_reader` | `7` → `8` |
| 636 | `init_reader` | `>` → `>=` |
| 636 | `init_reader` | `8` → `9` |
| 645 | `init_reader` | `seq` → `!(seq)` |
| 661 | `init_reader` | `>` → `>=` |
| 661 | `init_reader` | `\|\|` → `&&` |
| 666 | `init_reader` | `&&` → `\|\|` |
| 671 | `init_reader` | `0` → `1` |
| 686 | `init_reader` | `\|\|` → `&&` |
| 714 | `drwav_init_with_metadata` | `\|` → `&` |
| 714 | `drwav_init_with_metadata` | `2` → `3` |
| 732 | `mem_seek` | `1` → `2` |
| 762 | `wide` | `1` → `0` |
| 783 | `file_reader` | `0` → `1` |
| 804 | `drwav_read_raw` | `4096` → `4095` |
| 806 | `drwav_read_raw` | `min` → `max` |
| 808 | `drwav_read_raw` | `+=` → `-=` |
| 817 | `swap` | `2` → `1` |
| 819 | `swap` | `..` → `..=` |
| 829 | `drwav_read_pcm_frames_le` | `/` → `*` |
| 867 | `fill_ima` | `<` → `<=` |
| 869 | `fill_ima` | `4` → `5` |
| 869 | `fill_ima` | `*` → `+` |
| 869 | `fill_ima` | `2` → `3` |
| 870 | `fill_ima` | `seek(w,s.bytesRemainingInBlock as i32,1);` → `(deleted)` |
| 965 | `adpcm` | `ima && (*w).ima.cachedFrameCount==0 && (*w).ima.bytesRemainingInBlock!` → `!(ima && (*w).ima.cachedFrameCount==0 && (*w).ima.bytesRemainingInBloc` |
| 965 | `adpcm` | `0` → `1` |
| 965 | `adpcm` | `fill_ima(w,c);` → `(deleted)` |
| 966 | `adpcm` | `0` → `1` |
| 997 | `decode` | `/` → `*` |
| 999 | `decode` | `1` → `2` |
| 999 | `decode` | `16` → `17` |
| 1006 | `decode` | `2048` → `2049` |
| 1006 | `decode` | `2048` → `2047` |
| 1019 | `decode` | `4096` → `4095` |
| 1047 | `decode` | `n!=0` → `!(n!=0)` |
| 1047 | `decode` | `0` → `1` |
| 1063 | `drwav_seek_to_pcm_frame` | `\|\|` → `&&` |
| 1071 | `drwav_seek_to_pcm_frame` | `2048` → `2047` |
| 1080 | `drwav_seek_to_pcm_frame` | `(*w).readCursorInPCMFrames=pos/f;` → `(deleted)` |
| 1081 | `drwav_seek_to_pcm_frame` | `<` → `<=` |
| 1115 | `raw` | `0` → `1` |
| 1115 | `raw` | `256` → `255` |
| 1116 | `raw` | `-=` → `+=` |
| 1116 | `raw` | `self.bytes(&b[..k]);` → `(deleted)` |
| 1118 | `raw` | `self.bytes(&[]);` → `(deleted)` |
| 1123 | `fixed` | `<` → `<=` |
| 1285 | `pre_write` | `2` → `3` |
| 1289 | `pre_write` | `w.write(zeroed());` → `(deleted)` |
| 1291 | `pre_write` | `false` → `true` |
| 1295 | `pre_write` | `8` → `7` |
| 1311 | `write_header` | `36` → `37` |
| 1314 | `write_header` | `36` → `37` |
| 1314 | `write_header` | `+` → `-` |
| 1318 | `write_header` | `104` → `103` |
| 1320 | `write_header` | `false` → `true` |
| 1334 | `write_header` | `(*w).sampleRate=fmt.sampleRate;` → `(deleted)` |
| 1358 | `mem_write` | `>` → `>=` |
| 1359 | `mem_write` | `0` → `1` |
| 1359 | `mem_write` | `256` → `257` |
| 1374 | `mem_writer` | `0` → `1` |
| 1374 | `mem_writer` | `*p=null_mut();` → `(deleted)` |
| 1383 | `drwav_init_memory_write_sequential` | `true` → `false` |
| 1386 | `drwav_init_memory_write_sequential_pcm_frames` | `true` → `false` |
| 1389 | `file_writer` | `0` → `1` |
| 1390 | `file_writer` | `pre_write(w,f,seq,Some(file_write),Some(file_seek),p,a) && write_heade` → `!(pre_write(w,f,seq,Some(file_write),Some(file_seek),p,a) && write_hea` |
| 1402 | `file_writer` | `0` → `1` |
| 1447 | `write_frames` | `0` → `1` |
| 1450 | `write_frames` | `0` → `1` |
| 1450 | `write_frames` | `0` → `1` |
| 1452 | `write_frames` | `0` → `1` |
| 1457 | `write_frames` | `4096` → `4097` |
| 1459 | `write_frames` | `done<total` → `!(done<total)` |
| 1459 | `write_frames` | `<` → `<=` |
| 1460 | `write_frames` | `*` → `+` |
| 1461 | `write_frames` | `ptr::copy_nonoverlapping(p.add(done),b.as_mut_ptr(),n);` → `(deleted)` |
| 1462 | `write_frames` | `..` → `..=` |
| 1464 | `write_frames` | `==` → `!=` |
| 1470 | `write_frames` | `0` → `1` |
| 1480 | `drwav_uninit` | `2` → `3` |
| 1484 | `drwav_uninit` | `write_pad(w);` → `(deleted)` |
| 1496 | `all` | `0` → `1` |
| 1509 | `all` | `a.release(p);` → `(deleted)` |
