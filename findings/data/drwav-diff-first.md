# Judge audit: dr_wav migration gate, revision a77bd02

**Detection rate: 166/294 (56.5%).** The judges accepted 128 distinct changed binaries.

A survivor is a changed binary the judges accepted. Some survivors behave the same as the original for every valid input, so the rate is a lower bound until each one is triaged.

| Outcome | Mutants |
|---|---:|
| Rejected by a judge | 165 |
| Timed out, counted as rejected | 1 |
| Accepted | 128 |
| Compiled to the original binary, excluded | 0 |
| Did not compile, excluded | 0 |

Source SHA-256 `42501ef5b76744a59d8838f21f2de94a8c1111ca0c5fe95fb0a681786df62cb5`. 294 mutants generated, 294 tested, seed 0.

## Judges

- **differential** rejected 166 distinct mutants

## Functions where no change was noticed

| Function | Distinct mutants accepted |
|---|---:|
| `write_frames` | 10 |
| `n32` | 9 |
| `decode` | 7 |
| `drwav_read_raw` | 5 |
| `drwav_seek_to_pcm_frame` | 4 |
| `mem_write` | 4 |
| `drwav_fmt_get_format` | 3 |
| `payload` | 3 |
| `adpcm` | 3 |
| `pre_write` | 3 |
| `file_writer` | 3 |
| `bpf` | 2 |
| `drwav_init_with_metadata` | 2 |
| `wide` | 2 |
| `all` | 2 |
| `grow` | 1 |
| `start` | 1 |
| `file_write` | 1 |
| `file_tell` | 1 |
| `file_reader` | 1 |
| `write` | 1 |
| `drwav_target_write_size_bytes` | 1 |
| `drwav_init_write_with_metadata` | 1 |
| `mem_write_seek` | 1 |
| `mem_writer` | 1 |
| `drwav_init_memory_write_sequential` | 1 |
| `drwav_init_memory_write_sequential_pcm_frames` | 1 |
| `drwav_version` | 1 |
| `drwav_take_ownership_of_metadata` | 1 |
| `drwav_uninit` | 1 |

## Functions with some survivors

| Function | Rejected | Tested |
|---|---:|---:|
| `init_reader` | 21 | 38 |
| `extra` | 2 | 10 |
| `write_header` | 1 | 9 |
| `materialize` | 25 | 30 |
| `fill_ima` | 2 | 5 |
| `fill_ms` | 6 | 9 |
| `collect_meta` | 8 | 10 |
| `raw` | 2 | 4 |
| `fmt` | 1 | 2 |
| `aiff_rate` | 4 | 5 |
| `list_item` | 12 | 13 |

## Survivors

| Line | Function | Change |
|---:|---|---|
| 174 | `grow` | `!p.is_null() && !q.is_null()` → `!(!p.is_null() && !q.is_null())` |
| 189 | `drwav_version` | `put(a,0);` → `(deleted)` |
| 207 | `drwav_fmt_get_format` | `==` → `!=` |
| 207 | `drwav_fmt_get_format` | `0xfffe` → `0xffff` |
| 207 | `drwav_fmt_get_format` | `0` → `1` |
| 237 | `n32` | `16` → `15` |
| 241 | `n32` | `1` → `2` |
| 242 | `n32` | `3` → `2` |
| 242 | `n32` | `16` → `17` |
| 245 | `n32` | `>>` → `<<` |
| 245 | `n32` | `16` → `17` |
| 246 | `n32` | `1` → `2` |
| 251 | `n32` | `1` → `2` |
| 254 | `n32` | `1` → `0` |
| 279 | `bpf` | `8` → `7` |
| 280 | `bpf` | `6` → `5` |
| 298 | `start` | `&&` → `\|\|` |
| 347 | `fmt` | `+=` → `-=` |
| 354 | `payload` | `0` → `1` |
| 354 | `payload` | `8192` → `8193` |
| 356 | `payload` | `-` → `+` |
| 398 | `collect_meta` | `0` → `1` |
| 399 | `collect_meta` | `4` → `3` |
| 435 | `extra` | `24` → `25` |
| 436 | `extra` | `4` → `5` |
| 436 | `extra` | `0` → `1` |
| 438 | `extra` | `64` → `63` |
| 438 | `extra` | `320` → `319` |
| 440 | `extra` | `1` → `2` |
| 441 | `extra` | `-` → `+` |
| 441 | `extra` | `1` → `2` |
| 453 | `materialize` | `f(null_mut(),a.pUserData);` → `(deleted)` |
| 474 | `materialize` | `8` → `9` |
| 475 | `materialize` | `false` → `true` |
| 481 | `materialize` | `8` → `9` |
| 493 | `materialize` | `1` → `2` |
| 518 | `drwav_take_ownership_of_metadata` | `(*w).metadataCount=0;` → `(deleted)` |
| 527 | `aiff_rate` | `\|\|` → `&&` |
| 559 | `init_reader` | `18` → `19` |
| 559 | `init_reader` | `\|\|` → `&&` |
| 564 | `init_reader` | `0` → `1` |
| 599 | `init_reader` | `unknown=matches!(c,RIFF\|RIFX) && data_size==u32::MAX as u64;` → `(deleted)` |
| 604 | `init_reader` | `from_le_bytes` → `from_be_bytes` |
| 621 | `init_reader` | `8` → `7` |
| 632 | `init_reader` | `7` → `6` |
| 633 | `init_reader` | `7` → `8` |
| 633 | `init_reader` | `8` → `9` |
| 633 | `init_reader` | `8` → `7` |
| 647 | `init_reader` | `-=` → `+=` |
| 658 | `init_reader` | `256` → `255` |
| 658 | `init_reader` | `0` → `1` |
| 663 | `init_reader` | `matches!(c,RIFF\|RIFX\|RF64) && !compressed(t)` → `!(matches!(c,RIFF\|RIFX\|RF64) && !compressed(t))` |
| 663 | `init_reader` | `fact=0;` → `(deleted)` |
| 669 | `init_reader` | `4096` → `4097` |
| 683 | `init_reader` | `\|\|` → `&&` |
| 711 | `drwav_init_with_metadata` | `\|` → `&` |
| 711 | `drwav_init_with_metadata` | `2` → `1` |
| 746 | `file_write` | `1` → `2` |
| 749 | `file_tell` | `<` → `<=` |
| 763 | `wide` | `0` → `1` |
| 763 | `wide` | `src=p;` → `(deleted)` |
| 781 | `file_reader` | `2` → `3` |
| 791 | `drwav_read_raw` | `\|\|` → `&&` |
| 794 | `drwav_read_raw` | `min` → `max` |
| 803 | `drwav_read_raw` | `-` → `+` |
| 805 | `drwav_read_raw` | `+=` → `-=` |
| 806 | `drwav_read_raw` | `<` → `<=` |
| 866 | `fill_ima` | `*` → `+` |
| 866 | `fill_ima` | `2` → `3` |
| 866 | `fill_ima` | `>=` → `>` |
| 914 | `fill_ms` | `<` → `<=` |
| 917 | `fill_ms` | `false` → `true` |
| 924 | `fill_ms` | `false` → `true` |
| 962 | `adpcm` | `==` → `!=` |
| 963 | `adpcm` | `&&` → `\|\|` |
| 963 | `adpcm` | `!=` → `==` |
| 996 | `decode` | `\|\|` → `&&` |
| 1004 | `decode` | `<` → `<=` |
| 1016 | `decode` | `4096` → `4097` |
| 1017 | `decode` | `<` → `<=` |
| 1027 | `decode` | `8` → `9` |
| 1044 | `decode` | `!=` → `==` |
| 1044 | `decode` | `0` → `1` |
| 1060 | `drwav_seek_to_pcm_frame` | `0` → `1` |
| 1066 | `drwav_seek_to_pcm_frame` | `0` → `1` |
| 1068 | `drwav_seek_to_pcm_frame` | `2048` → `2047` |
| 1081 | `drwav_seek_to_pcm_frame` | `0` → `1` |
| 1100 | `write` | `0` → `1` |
| 1109 | `raw` | `256` → `255` |
| 1110 | `raw` | `!=` → `==` |
| 1135 | `list_item` | `3` → `4` |
| 1259 | `drwav_target_write_size_bytes` | `0` → `1` |
| 1264 | `pre_write` | `\|\|` → `&&` |
| 1268 | `pre_write` | `w.write(zeroed());` → `(deleted)` |
| 1270 | `pre_write` | `false` → `true` |
| 1286 | `write_header` | `>` → `>=` |
| 1290 | `write_header` | `36` → `35` |
| 1293 | `write_header` | `36` → `35` |
| 1293 | `write_header` | `/` → `*` |
| 1297 | `write_header` | `+` → `-` |
| 1301 | `write_header` | `0` → `1` |
| 1310 | `write_header` | `24` → `25` |
| 1313 | `write_header` | `(*w).sampleRate=fmt.sampleRate;` → `(deleted)` |
| 1319 | `drwav_init_write_with_metadata` | `0` → `1` |
| 1338 | `mem_write` | `m.dataCapacity==0` → `!(m.dataCapacity==0)` |
| 1338 | `mem_write` | `256` → `257` |
| 1338 | `mem_write` | `256` → `255` |
| 1343 | `mem_write` | `0` → `1` |
| 1349 | `mem_write_seek` | `1` → `2` |
| 1354 | `mem_writer` | `0` → `1` |
| 1362 | `drwav_init_memory_write_sequential` | `true` → `false` |
| 1365 | `drwav_init_memory_write_sequential_pcm_frames` | `f.is_null()` → `!(f.is_null())` |
| 1368 | `file_writer` | `p.is_null()` → `!(p.is_null())` |
| 1369 | `file_writer` | `pre_write(w,f,seq,Some(file_write),Some(file_seek),p,a) && write_heade` → `!(pre_write(w,f,seq,Some(file_write),Some(file_seek),p,a) && write_hea` |
| 1369 | `file_writer` | `&&` → `\|\|` |
| 1426 | `write_frames` | `0` → `1` |
| 1429 | `write_frames` | `\|\|` → `&&` |
| 1429 | `write_frames` | `0` → `1` |
| 1435 | `write_frames` | `/` → `*` |
| 1436 | `write_frames` | `4096` → `4095` |
| 1438 | `write_frames` | `<` → `<=` |
| 1439 | `write_frames` | `-` → `+` |
| 1439 | `write_frames` | `/` → `*` |
| 1440 | `write_frames` | `ptr::copy_nonoverlapping(p.add(done),b.as_mut_ptr(),n);` → `(deleted)` |
| 1443 | `write_frames` | `n==0` → `!(n==0)` |
| 1463 | `drwav_uninit` | `write_pad(w);` → `(deleted)` |
| 1475 | `all` | `0` → `1` |
| 1488 | `all` | `a.release(p);` → `(deleted)` |
