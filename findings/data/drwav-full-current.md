# Judge audit: dr_wav full acceptance, revision 26f3ad1

**Detection rate: 247/528 (46.8%), 95% interval 42.6% to 51.0% over all generated mutants.** The judges accepted 281 distinct changed binaries.

A survivor is a changed binary the judges accepted. Some survivors behave the same as the original for every valid input, so the rate is a lower bound until each one is triaged.

| Outcome | Mutants |
|---|---:|
| Rejected by a judge | 244 |
| Timed out, counted as rejected | 4 |
| Accepted | 284 |
| Compiled to the original binary, excluded | 0 |
| Did not compile, excluded | 68 |

Source SHA-256 `709b38af273600f381bfb5405ef53e42317797d731b3d3feb94415adac5f7111`. 3371 mutants generated, 600 tested, seed 0.

## Judges

- **gate** rejected 127 distinct mutants
- **upstream** rejected 111 distinct mutants
- **downstream** rejected 0 distinct mutants
- **proofs** rejected 9 distinct mutants

## Functions where no change was noticed

| Function | Distinct mutants accepted |
|---|---:|
| `extra` | 13 |
| `meta_kind` | 10 |
| `fixed` | 5 |
| `aiff_rate` | 5 |
| `raw` | 5 |
| `text` | 3 |
| `file_writer` | 3 |
| `drwav_init_with_metadata` | 2 |
| `swap` | 2 |
| `drwav_uninit` | 2 |
| `grow` | 1 |
| `get` | 1 |
| `copy` | 1 |
| `mem_seek` | 1 |
| `wide` | 1 |
| `file_reader` | 1 |
| `drwav_read_pcm_frames_be` | 1 |
| `drwav_init_write_with_metadata` | 1 |
| `drwav_init_memory_write_sequential` | 1 |
| `drwav_init_memory_write_sequential_pcm_frames` | 1 |

## Functions with some survivors

| Function | Rejected | Tested |
|---|---:|---:|
| `init_reader` | 18 | 60 |
| `materialize` | 1 | 33 |
| `metadata_write` | 5 | 34 |
| `drwav_read_pcm_frames` | 8 | 33 |
| `write_frames` | 7 | 19 |
| `list_item` | 2 | 13 |
| `collect_meta` | 3 | 12 |
| `decode` | 21 | 30 |
| `fill_ima` | 18 | 25 |
| `fill_ms` | 25 | 32 |
| `adpcm` | 5 | 11 |
| `write_header` | 13 | 19 |
| `drwav_seek_to_pcm_frame` | 8 | 12 |
| `pre_write` | 3 | 7 |
| `n32` | 11 | 14 |
| `drwav_read_raw` | 4 | 7 |
| `mem_write` | 2 | 5 |
| `fmt` | 8 | 10 |
| `mem_writer` | 1 | 3 |
| `all` | 1 | 3 |
| `bpf` | 3 | 4 |
| `start` | 2 | 3 |
| `drwav_read_pcm_frames_le` | 1 | 2 |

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
| 374 | `meta_kind` | `*` → `+` |
| 374 | `meta_kind` | `28` → `27` |
| 374 | `meta_kind` | `32` → `33` |
| 378 | `meta_kind` | `4` → `3` |
| 378 | `meta_kind` | `24` → `25` |
| 378 | `meta_kind` | `24` → `23` |
| 379 | `meta_kind` | `16` → `15` |
| 380 | `meta_kind` | `602` → `601` |
| 382 | `meta_kind` | `1` → `0` |
| 387 | `meta_kind` | `20` → `19` |
| 399 | `collect_meta` | `1` → `0` |
| 401 | `collect_meta` | `0` → `1` |
| 402 | `collect_meta` | `>=` → `>` |
| 406 | `collect_meta` | `&id==b"adtl"` → `!(&id==b"adtl")` |
| 407 | `collect_meta` | `b.len()-p<4` → `!(b.len()-p<4)` |
| 409 | `collect_meta` | `+=` → `-=` |
| 409 | `collect_meta` | `4` → `5` |
| 410 | `collect_meta` | `>` → `>=` |
| 411 | `collect_meta` | `add_meta(out,id,loc,b[p..p+n].to_vec());` → `(deleted)` |
| 418 | `copy` | `%` → `/` |
| 427 | `text` | `1` → `2` |
| 430 | `fixed` | `==` → `!=` |
| 438 | `extra` | `2` → `3` |
| 438 | `extra` | `7` → `8` |
| 439 | `extra` | `16` → `17` |
| 441 | `extra` | `32` → `31` |
| 441 | `extra` | `..` → `..=` |
| 442 | `extra` | `==` → `!=` |
| 442 | `extra` | `1` → `2` |
| 442 | `extra` | `+` → `-` |
| 442 | `extra` | `1` → `2` |
| 444 | `extra` | `128` → `129` |
| 444 | `extra` | `4` → `3` |
| 445 | `extra` | `20` → `21` |
| 446 | `extra` | `1` → `2` |
| 454 | `materialize` | `\|\|` → `&&` |
| 454 | `materialize` | `>` → `>=` |
| 459 | `materialize` | `ptr::write_bytes(p,0,meta.len());` → `(deleted)` |
| 467 | `materialize` | `1` → `0` |
| 468 | `materialize` | `1` → `2` |
| 472 | `materialize` | `36` → `35` |
| 475 | `materialize` | `16` → `15` |
| 475 | `materialize` | `20` → `21` |
| 476 | `materialize` | `24` → `25` |
| 477 | `materialize` | `36` → `35` |
| 478 | `materialize` | `1` → `2` |
| 478 | `materialize` | `1` → `0` |
| 482 | `materialize` | `8` → `9` |
| 482 | `materialize` | `8` → `7` |
| 484 | `materialize` | `..` → `..=` |
| 484 | `materialize` | `24` → `23` |
| 484 | `materialize` | `8` → `9` |
| 486 | `materialize` | `16` → `15` |
| 487 | `materialize` | `32` → `31` |
| 489 | `materialize` | `..` → `..=` |
| 492 | `materialize` | `338` → `337` |
| 492 | `materialize` | `412` → `411` |
| 492 | `materialize` | `false` → `true` |
| 493 | `materialize` | `416` → `417` |
| 494 | `materialize` | `420` → `419` |
| 495 | `materialize` | `602` → `603` |
| 496 | `materialize` | `602` → `601` |
| 496 | `materialize` | `602` → `601` |
| 496 | `materialize` | `1` → `2` |
| 498 | `materialize` | `64` → `65` |
| 499 | `materialize` | `4` → `5` |
| 516 | `materialize` | `(*w).metadataCount=meta.len() as u32;` → `(deleted)` |
| 529 | `aiff_rate` | `&` → `\|` |
| 530 | `aiff_rate` | `63` → `64` |
| 531 | `aiff_rate` | `0` → `1` |
| 532 | `aiff_rate` | `0x8000` → `0x8001` |
| 532 | `aiff_rate` | `0x8000` → `0x7fff` |
| 536 | `init_reader` | `1` → `2` |
| 538 | `init_reader` | `!seq` → `!(!seq)` |
| 541 | `init_reader` | `2` → `3` |
| 555 | `init_reader` | `80` → `81` |
| 555 | `init_reader` | `80` → `79` |
| 562 | `init_reader` | `n<18 \|\| (&form!=b"AIFF" && &form!=b"AIFC")` → `!(n<18 \|\| (&form!=b"AIFF" && &form!=b"AIFC"))` |
| 562 | `init_reader` | `18` → `19` |
| 563 | `init_reader` | `aifc=&form==b"AIFC";` → `(deleted)` |
| 564 | `init_reader` | `\|\|` → `&&` |
| 567 | `init_reader` | `0` → `1` |
| 570 | `init_reader` | `24` → `25` |
| 606 | `init_reader` | `n<8` → `!(n<8)` |
| 606 | `init_reader` | `8` → `9` |
| 606 | `init_reader` | `8` → `7` |
| 607 | `init_reader` | `fact=u64::from_le_bytes(i.get()?);` → `(deleted)` |
| 613 | `init_reader` | `18` → `17` |
| 620 | `init_reader` | `8` → `7` |
| 620 | `init_reader` | `..` → `..=` |
| 622 | `init_reader` | `18` → `19` |
| 622 | `init_reader` | `..` → `..=` |
| 624 | `init_reader` | `==` → `!=` |
| 626 | `init_reader` | `3` → `2` |
| 635 | `init_reader` | `8` → `9` |
| 636 | `init_reader` | `6` → `7` |
| 636 | `init_reader` | `6` → `5` |
| 636 | `init_reader` | `7` → `8` |
| 636 | `init_reader` | `&&` → `\|\|` |
| 636 | `init_reader` | `>` → `>=` |
| 636 | `init_reader` | `8` → `9` |
| 643 | `init_reader` | `data_pos=Some(i.pos.checked_add(off)?);` → `(deleted)` |
| 645 | `init_reader` | `seq` → `!(seq)` |
| 661 | `init_reader` | `>` → `>=` |
| 661 | `init_reader` | `\|\|` → `&&` |
| 665 | `init_reader` | `0xfffe` → `0xfffd` |
| 666 | `init_reader` | `&&` → `\|\|` |
| 668 | `init_reader` | `data_size=data_size.min(n.checked_sub(pos)?);` → `(deleted)` |
| 671 | `init_reader` | `0` → `1` |
| 686 | `init_reader` | `\|\|` → `&&` |
| 694 | `init_reader` | `*` → `+` |
| 695 | `init_reader` | `>=` → `>` |
| 696 | `init_reader` | `t==17` → `!(t==17)` |
| 696 | `init_reader` | `17` → `18` |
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
| 836 | `drwav_read_pcm_frames_be` | `c!=0` → `!(c!=0)` |
| 843 | `drwav_read_pcm_frames` | `\|\|` → `&&` |
| 843 | `drwav_read_pcm_frames` | `0` → `1` |
| 847 | `drwav_read_pcm_frames` | `*` → `+` |
| 855 | `drwav_read_pcm_frames` | `9` → `8` |
| 855 | `drwav_read_pcm_frames` | `10` → `9` |
| 855 | `drwav_read_pcm_frames` | `19` → `20` |
| 855 | `drwav_read_pcm_frames` | `31` → `30` |
| 855 | `drwav_read_pcm_frames` | `60` → `61` |
| 855 | `drwav_read_pcm_frames` | `66` → `67` |
| 855 | `drwav_read_pcm_frames` | `107` → `106` |
| 856 | `drwav_read_pcm_frames` | `190` → `191` |
| 856 | `drwav_read_pcm_frames` | `230` → `231` |
| 856 | `drwav_read_pcm_frames` | `307` → `306` |
| 856 | `drwav_read_pcm_frames` | `494` → `495` |
| 856 | `drwav_read_pcm_frames` | `876` → `877` |
| 856 | `drwav_read_pcm_frames` | `963` → `964` |
| 857 | `drwav_read_pcm_frames` | `1166` → `1167` |
| 857 | `drwav_read_pcm_frames` | `1878` → `1877` |
| 857 | `drwav_read_pcm_frames` | `4026` → `4025` |
| 858 | `drwav_read_pcm_frames` | `10442` → `10443` |
| 858 | `drwav_read_pcm_frames` | `11487` → `11486` |
| 858 | `drwav_read_pcm_frames` | `20350` → `20351` |
| 858 | `drwav_read_pcm_frames` | `22385` → `22386` |
| 859 | `drwav_read_pcm_frames` | `27086` → `27087` |
| 859 | `drwav_read_pcm_frames` | `32767` → `32766` |
| 867 | `fill_ima` | `<` → `<=` |
| 869 | `fill_ima` | `4` → `5` |
| 869 | `fill_ima` | `*` → `+` |
| 869 | `fill_ima` | `2` → `3` |
| 870 | `fill_ima` | `seek(w,s.bytesRemainingInBlock as i32,1);` → `(deleted)` |
| 883 | `fill_ima` | `false` → `true` |
| 893 | `fill_ima` | `+` → `-` |
| 911 | `fill_ms` | `+` → `-` |
| 917 | `fill_ms` | `..` → `..=` |
| 922 | `fill_ms` | `614` → `613` |
| 923 | `fill_ms` | `64` → `65` |
| 923 | `fill_ms` | `460` → `461` |
| 923 | `fill_ms` | `208` → `207` |
| 923 | `fill_ms` | `232` → `233` |
| 940 | `adpcm` | `2` → `1` |
| 949 | `adpcm` | `+` → `-` |
| 965 | `adpcm` | `ima && (*w).ima.cachedFrameCount==0 && (*w).ima.bytesRemainingInBlock!` → `!(ima && (*w).ima.cachedFrameCount==0 && (*w).ima.bytesRemainingInBloc` |
| 965 | `adpcm` | `0` → `1` |
| 965 | `adpcm` | `fill_ima(w,c);` → `(deleted)` |
| 966 | `adpcm` | `0` → `1` |
| 997 | `decode` | `/` → `*` |
| 999 | `decode` | `1` → `2` |
| 999 | `decode` | `16` → `17` |
| 1000 | `decode` | `3` → `2` |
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
| 1121 | `fixed` | `+=` → `-=` |
| 1123 | `fixed` | `<` → `<=` |
| 1123 | `fixed` | `0` → `1` |
| 1123 | `fixed` | `1` → `2` |
| 1132 | `text` | `n!=0` → `!(n!=0)` |
| 1132 | `text` | `0` → `1` |
| 1142 | `list_item` | `==` → `!=` |
| 1142 | `list_item` | `2` → `3` |
| 1142 | `list_item` | `1` → `2` |
| 1142 | `list_item` | `23` → `22` |
| 1144 | `list_item` | `!=` → `==` |
| 1144 | `list_item` | `0` → `1` |
| 1145 | `list_item` | `==` → `!=` |
| 1145 | `list_item` | `3` → `2` |
| 1147 | `list_item` | `4` → `5` |
| 1147 | `list_item` | `!=` → `==` |
| 1148 | `list_item` | `20` → `19` |
| 1166 | `metadata_write` | `36u32` → `35u32` |
| 1166 | `metadata_write` | `wrapping_add` → `wrapping_sub` |
| 1166 | `metadata_write` | `24u32` → `23u32` |
| 1169 | `metadata_write` | `o.u32(v);` → `(deleted)` |
| 1170 | `metadata_write` | `o.n+=24*x.sampleLoopCount as u64;` → `(deleted)` |
| 1177 | `metadata_write` | `o.raw(x.pSamplerSpecificData,x.samplerSpecificDataSizeInBytes as usize` → `(deleted)` |
| 1190 | `metadata_write` | `24u32` → `25u32` |
| 1191 | `metadata_write` | `o.u32(x.cuePointCount);` → `(deleted)` |
| 1192 | `metadata_write` | `o.n+=24*x.cuePointCount as u64;` → `(deleted)` |
| 1197 | `metadata_write` | `o.u32(q.blockStart);` → `(deleted)` |
| 1197 | `metadata_write` | `o.u32(q.sampleOffset);` → `(deleted)` |
| 1202 | `metadata_write` | `16` → `17` |
| 1204 | `metadata_write` | `24` → `25` |
| 1205 | `metadata_write` | `o.u32(x.numBeats);` → `(deleted)` |
| 1211 | `metadata_write` | `256` → `255` |
| 1213 | `metadata_write` | `8` → `7` |
| 1217 | `metadata_write` | `0` → `1` |
| 1218 | `metadata_write` | `x.codingHistorySize!=0` → `!(x.codingHistorySize!=0)` |
| 1229 | `metadata_write` | `%` → `/` |
| 1229 | `metadata_write` | `2` → `1` |
| 1232 | `metadata_write` | `loc==2` → `!(loc==2)` |
| 1232 | `metadata_write` | `2` → `1` |
| 1234 | `metadata_write` | `true` → `false` |
| 1239 | `metadata_write` | `o.u32(x.cuePointId);` → `(deleted)` |
| 1240 | `metadata_write` | `256` → `255` |
| 1242 | `metadata_write` | `o.u32(x.sampleLength);` → `(deleted)` |
| 1243 | `metadata_write` | `o.u16(x.language);` → `(deleted)` |
| 1248 | `metadata_write` | `2` → `1` |
| 1248 | `metadata_write` | `0` → `1` |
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
| 1340 | `drwav_init_write_with_metadata` | `false` → `true` |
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
