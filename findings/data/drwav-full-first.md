# Judge audit: dr_wav full acceptance, revision a77bd02

**Detection rate: 224/518 (43.2%), 95% interval 39.0% to 47.5% over all generated mutants.** The judges accepted 294 distinct changed binaries.

A survivor is a changed binary the judges accepted. Some survivors behave the same as the original for every valid input, so the rate is a lower bound until each one is triaged.

| Outcome | Mutants |
|---|---:|
| Rejected by a judge | 226 |
| Timed out, counted as rejected | 2 |
| Accepted | 298 |
| Compiled to the original binary, excluded | 3 |
| Did not compile, excluded | 71 |

Source SHA-256 `42501ef5b76744a59d8838f21f2de94a8c1111ca0c5fe95fb0a681786df62cb5`. 3369 mutants generated, 600 tested, seed 0.

## Judges

- **gate** rejected 113 distinct mutants
- **upstream** rejected 111 distinct mutants
- **downstream** rejected 0 distinct mutants
- **proofs** rejected 0 distinct mutants

## Functions where no change was noticed

| Function | Distinct mutants accepted |
|---|---:|
| `metadata_write` | 33 |
| `list_item` | 13 |
| `meta_kind` | 11 |
| `extra` | 10 |
| `fixed` | 6 |
| `aiff_rate` | 5 |
| `raw` | 4 |
| `drwav_fmt_get_format` | 3 |
| `file_writer` | 3 |
| `text` | 2 |
| `drwav_init_with_metadata` | 2 |
| `wide` | 2 |
| `swap` | 2 |
| `drwav_read_pcm_frames_be` | 2 |
| `grow` | 1 |
| `start` | 1 |
| `file_write` | 1 |
| `file_tell` | 1 |
| `file_reader` | 1 |
| `write` | 1 |
| `plus_text` | 1 |
| `drwav_target_write_size_bytes` | 1 |
| `drwav_init_write_with_metadata` | 1 |
| `mem_write_seek` | 1 |
| `drwav_init_memory_write_sequential` | 1 |
| `drwav_init_memory_write_sequential_pcm_frames` | 1 |
| `drwav_version` | 1 |
| `drwav_take_ownership_of_metadata` | 1 |

## Functions with some survivors

| Function | Rejected | Tested |
|---|---:|---:|
| `init_reader` | 21 | 59 |
| `materialize` | 3 | 33 |
| `drwav_read_pcm_frames` | 8 | 31 |
| `collect_meta` | 4 | 14 |
| `write_frames` | 5 | 15 |
| `n32` | 4 | 13 |
| `fill_ms` | 24 | 33 |
| `write_header` | 11 | 20 |
| `decode` | 20 | 27 |
| `drwav_read_raw` | 3 | 8 |
| `fill_ima` | 21 | 26 |
| `drwav_seek_to_pcm_frame` | 7 | 11 |
| `mem_write` | 1 | 5 |
| `payload` | 1 | 4 |
| `adpcm` | 8 | 11 |
| `pre_write` | 3 | 6 |
| `bpf` | 2 | 4 |
| `fmt` | 5 | 7 |
| `all` | 2 | 4 |
| `padding` | 2 | 3 |
| `mem_writer` | 2 | 3 |
| `write_pad` | 1 | 2 |
| `drwav_uninit` | 1 | 2 |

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
| 274 | `padding` | `2` → `1` |
| 279 | `bpf` | `8` → `7` |
| 280 | `bpf` | `6` → `5` |
| 298 | `start` | `&&` → `\|\|` |
| 344 | `fmt` | `f.subFormat.copy_from_slice(&b[6..]);` → `(deleted)` |
| 347 | `fmt` | `+=` → `-=` |
| 354 | `payload` | `0` → `1` |
| 354 | `payload` | `8192` → `8193` |
| 356 | `payload` | `-` → `+` |
| 371 | `meta_kind` | `28` → `27` |
| 371 | `meta_kind` | `32` → `33` |
| 371 | `meta_kind` | `>` → `>=` |
| 375 | `meta_kind` | `24` → `25` |
| 375 | `meta_kind` | `8` → `9` |
| 375 | `meta_kind` | `8` → `7` |
| 377 | `meta_kind` | `<` → `<=` |
| 377 | `meta_kind` | `32` → `31` |
| 383 | `meta_kind` | `n<4` → `!(n<4)` |
| 384 | `meta_kind` | `256` → `255` |
| 386 | `meta_kind` | `1` → `2` |
| 396 | `collect_meta` | `!=` → `==` |
| 396 | `collect_meta` | `add_meta(out,id,1,b);` → `(deleted)` |
| 398 | `collect_meta` | `0` → `1` |
| 399 | `collect_meta` | `4` → `3` |
| 403 | `collect_meta` | `3` → `4` |
| 404 | `collect_meta` | `<` → `<=` |
| 406 | `collect_meta` | `4` → `3` |
| 407 | `collect_meta` | `n as u64+(n%2) as u64>(b.len()-p) as u64` → `!(n as u64+(n%2) as u64>(b.len()-p) as u64)` |
| 409 | `collect_meta` | `+` → `-` |
| 409 | `collect_meta` | `p+=n+n%2;` → `(deleted)` |
| 424 | `text` | `true` → `false` |
| 428 | `fixed` | `..` → `..=` |
| 435 | `extra` | `24` → `25` |
| 436 | `extra` | `4` → `5` |
| 436 | `extra` | `0` → `1` |
| 438 | `extra` | `64` → `63` |
| 438 | `extra` | `320` → `319` |
| 439 | `extra` | `+` → `-` |
| 440 | `extra` | `1` → `2` |
| 441 | `extra` | `-` → `+` |
| 441 | `extra` | `1` → `2` |
| 442 | `extra` | `+` → `-` |
| 448 | `materialize` | `meta.is_empty()` → `!(meta.is_empty())` |
| 453 | `materialize` | `f(null_mut(),a.pUserData);` → `(deleted)` |
| 465 | `materialize` | `false` → `true` |
| 469 | `materialize` | `24` → `25` |
| 472 | `materialize` | `20` → `19` |
| 473 | `materialize` | `24` → `25` |
| 474 | `materialize` | `36` → `37` |
| 474 | `materialize` | `8` → `9` |
| 475 | `materialize` | `false` → `true` |
| 478 | `materialize` | `4` → `5` |
| 480 | `materialize` | `0` → `1` |
| 481 | `materialize` | `4` → `5` |
| 481 | `materialize` | `4` → `3` |
| 481 | `materialize` | `8` → `9` |
| 481 | `materialize` | `false` → `true` |
| 484 | `materialize` | `32` → `33` |
| 485 | `materialize` | `256` → `257` |
| 486 | `materialize` | `320` → `319` |
| 489 | `materialize` | `346` → `345` |
| 489 | `materialize` | `1` → `0` |
| 490 | `materialize` | `412` → `411` |
| 491 | `materialize` | `418` → `419` |
| 492 | `materialize` | `602` → `603` |
| 493 | `materialize` | `b.len()==602` → `!(b.len()==602)` |
| 493 | `materialize` | `602` → `601` |
| 493 | `materialize` | `1` → `2` |
| 493 | `materialize` | `1` → `0` |
| 493 | `materialize` | `true` → `false` |
| 502 | `materialize` | `4` → `5` |
| 513 | `materialize` | `(*w).metadataCount=meta.len() as u32;` → `(deleted)` |
| 518 | `drwav_take_ownership_of_metadata` | `(*w).metadataCount=0;` → `(deleted)` |
| 526 | `aiff_rate` | `0x7fff` → `0x7ffe` |
| 527 | `aiff_rate` | `\|\|` → `&&` |
| 529 | `aiff_rate` | `&` → `\|` |
| 529 | `aiff_rate` | `!=` → `==` |
| 530 | `aiff_rate` | `63` → `64` |
| 533 | `init_reader` | `!=` → `==` |
| 538 | `init_reader` | `seek(w,0,2) && t((*w).pUserData,&mut n)!=0 && n>=0` → `!(seek(w,0,2) && t((*w).pUserData,&mut n)!=0 && n>=0)` |
| 559 | `init_reader` | `18` → `19` |
| 559 | `init_reader` | `\|\|` → `&&` |
| 564 | `init_reader` | `0` → `1` |
| 599 | `init_reader` | `unknown=matches!(c,RIFF\|RIFX) && data_size==u32::MAX as u64;` → `(deleted)` |
| 603 | `init_reader` | `8` → `9` |
| 604 | `init_reader` | `from_le_bytes` → `from_be_bytes` |
| 604 | `init_reader` | `-=` → `+=` |
| 609 | `init_reader` | `&&` → `\|\|` |
| 610 | `init_reader` | `!=` → `==` |
| 610 | `init_reader` | `&&` → `\|\|` |
| 617 | `init_reader` | `18` → `17` |
| 619 | `init_reader` | `..` → `..=` |
| 619 | `init_reader` | `22` → `23` |
| 620 | `init_reader` | `1` → `0` |
| 621 | `init_reader` | `8` → `7` |
| 624 | `init_reader` | `6` → `7` |
| 632 | `init_reader` | `7` → `6` |
| 633 | `init_reader` | `matches!(t,6\|7) && rounded>8` → `!(matches!(t,6\|7) && rounded>8)` |
| 633 | `init_reader` | `7` → `8` |
| 633 | `init_reader` | `&&` → `\|\|` |
| 633 | `init_reader` | `8` → `9` |
| 633 | `init_reader` | `8` → `7` |
| 635 | `init_reader` | `left=n-count as u64;` → `(deleted)` |
| 647 | `init_reader` | `-=` → `+=` |
| 658 | `init_reader` | `256` → `255` |
| 658 | `init_reader` | `0` → `1` |
| 662 | `init_reader` | `0xfffe` → `0xffff` |
| 663 | `init_reader` | `matches!(c,RIFF\|RIFX\|RF64) && !compressed(t)` → `!(matches!(c,RIFF\|RIFX\|RF64) && !compressed(t))` |
| 663 | `init_reader` | `fact=0;` → `(deleted)` |
| 669 | `init_reader` | `4096` → `4097` |
| 683 | `init_reader` | `\|\|` → `&&` |
| 683 | `init_reader` | `>` → `>=` |
| 691 | `init_reader` | `==` → `!=` |
| 693 | `init_reader` | `*` → `+` |
| 693 | `init_reader` | `17` → `18` |
| 693 | `init_reader` | `0` → `1` |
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
| 816 | `swap` | `0` → `1` |
| 818 | `swap` | `0` → `1` |
| 831 | `drwav_read_pcm_frames_be` | `!=` → `==` |
| 833 | `drwav_read_pcm_frames_be` | `0` → `1` |
| 842 | `drwav_read_pcm_frames` | `1` → `2` |
| 852 | `drwav_read_pcm_frames` | `9` → `8` |
| 852 | `drwav_read_pcm_frames` | `10` → `9` |
| 852 | `drwav_read_pcm_frames` | `11` → `10` |
| 852 | `drwav_read_pcm_frames` | `21` → `22` |
| 852 | `drwav_read_pcm_frames` | `37` → `38` |
| 852 | `drwav_read_pcm_frames` | `66` → `67` |
| 852 | `drwav_read_pcm_frames` | `118` → `117` |
| 853 | `drwav_read_pcm_frames` | `209` → `210` |
| 853 | `drwav_read_pcm_frames` | `253` → `254` |
| 853 | `drwav_read_pcm_frames` | `449` → `448` |
| 853 | `drwav_read_pcm_frames` | `544` → `545` |
| 853 | `drwav_read_pcm_frames` | `963` → `964` |
| 854 | `drwav_read_pcm_frames` | `1060` → `1061` |
| 854 | `drwav_read_pcm_frames` | `1282` → `1283` |
| 854 | `drwav_read_pcm_frames` | `1707` → `1706` |
| 854 | `drwav_read_pcm_frames` | `2066` → `2065` |
| 854 | `drwav_read_pcm_frames` | `4428` → `4427` |
| 855 | `drwav_read_pcm_frames` | `11487` → `11486` |
| 855 | `drwav_read_pcm_frames` | `12635` → `12634` |
| 855 | `drwav_read_pcm_frames` | `20350` → `20349` |
| 855 | `drwav_read_pcm_frames` | `22385` → `22386` |
| 856 | `drwav_read_pcm_frames` | `29794` → `29795` |
| 866 | `fill_ima` | `*` → `+` |
| 866 | `fill_ima` | `2` → `3` |
| 866 | `fill_ima` | `>=` → `>` |
| 889 | `fill_ima` | `4` → `5` |
| 890 | `fill_ima` | `+` → `-` |
| 908 | `fill_ms` | `2` → `3` |
| 908 | `fill_ms` | `2` → `1` |
| 910 | `fill_ms` | `+` → `-` |
| 914 | `fill_ms` | `..` → `..=` |
| 914 | `fill_ms` | `<` → `<=` |
| 917 | `fill_ms` | `false` → `true` |
| 920 | `fill_ms` | `208` → `209` |
| 920 | `fill_ms` | `392` → `391` |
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
| 1106 | `raw` | `self.n+=n as u64;` → `(deleted)` |
| 1109 | `raw` | `256` → `255` |
| 1110 | `raw` | `!=` → `==` |
| 1111 | `raw` | `self.bytes(slice::from_raw_parts(p,n));` → `(deleted)` |
| 1115 | `fixed` | `+=` → `-=` |
| 1117 | `fixed` | `!p.is_null()` → `!(!p.is_null())` |
| 1117 | `fixed` | `!=` → `==` |
| 1117 | `fixed` | `1` → `2` |
| 1119 | `fixed` | `..` → `..=` |
| 1126 | `text` | `0` → `1` |
| 1129 | `plus_text` | `n==0` → `!(n==0)` |
| 1135 | `list_item` | `3` → `4` |
| 1136 | `list_item` | `2` → `3` |
| 1136 | `list_item` | `2` → `1` |
| 1136 | `list_item` | `&&` → `\|\|` |
| 1136 | `list_item` | `&&` → `\|\|` |
| 1138 | `list_item` | `9` → `10` |
| 1139 | `list_item` | `loc==3` → `!(loc==3)` |
| 1139 | `list_item` | `3` → `2` |
| 1141 | `list_item` | `64` → `63` |
| 1141 | `list_item` | `128` → `127` |
| 1141 | `list_item` | `+` → `-` |
| 1142 | `list_item` | `256` → `257` |
| 1142 | `list_item` | `true` → `false` |
| 1148 | `metadata_write` | `==` → `!=` |
| 1154 | `metadata_write` | `1` → `2` |
| 1156 | `metadata_write` | `o.head(&x.id,x.dataSizeInBytes);` → `(deleted)` |
| 1158 | `metadata_write` | `2` → `1` |
| 1160 | `metadata_write` | `24u32` → `25u32` |
| 1160 | `metadata_write` | `24u32` → `23u32` |
| 1161 | `metadata_write` | `o.head(b"smpl",n);` → `(deleted)` |
| 1163 | `metadata_write` | `o.u32(v);` → `(deleted)` |
| 1164 | `metadata_write` | `w.is_null()` → `!(w.is_null())` |
| 1164 | `metadata_write` | `o.n+=24*x.sampleLoopCount as u64;` → `(deleted)` |
| 1185 | `metadata_write` | `o.head(b"cue ",n);` → `(deleted)` |
| 1186 | `metadata_write` | `w.is_null()` → `!(w.is_null())` |
| 1190 | `metadata_write` | `o.u32(q.id);` → `(deleted)` |
| 1191 | `metadata_write` | `o.u32(q.blockStart);` → `(deleted)` |
| 1191 | `metadata_write` | `o.u32(q.sampleOffset);` → `(deleted)` |
| 1198 | `metadata_write` | `24` → `25` |
| 1199 | `metadata_write` | `o.u32(x.reserved2.to_bits());` → `(deleted)` |
| 1200 | `metadata_write` | `24` → `25` |
| 1205 | `metadata_write` | `32` → `31` |
| 1208 | `metadata_write` | `32` → `33` |
| 1211 | `metadata_write` | `180` → `179` |
| 1212 | `metadata_write` | `0` → `1` |
| 1219 | `metadata_write` | `3` → `2` |
| 1223 | `metadata_write` | `2` → `1` |
| 1226 | `metadata_write` | `loc==2` → `!(loc==2)` |
| 1226 | `metadata_write` | `2` → `3` |
| 1230 | `metadata_write` | `o.head(&id,n);` → `(deleted)` |
| 1232 | `metadata_write` | `1` → `2` |
| 1232 | `metadata_write` | `1` → `0` |
| 1236 | `metadata_write` | `o.u32(x.cuePointId);` → `(deleted)` |
| 1237 | `metadata_write` | `o.u16(x.country);` → `(deleted)` |
| 1242 | `metadata_write` | `%` → `/` |
| 1242 | `metadata_write` | `0` → `1` |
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
| 1307 | `write_header` | `o.n+=metadata_write(w,(*w).pMetadata,(*w).metadataCount);` → `(deleted)` |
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
| 1390 | `write_pad` | `0` → `1` |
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
