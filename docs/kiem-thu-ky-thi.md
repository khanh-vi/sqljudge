# Kiểm thử chấm điểm kỳ thi (ICPC, IOI, đóng băng) và dữ liệu demo

Cập nhật: 18/12/2026

Script [`scripts/test_contest.py`](../scripts/test_contest.py) kiểm tra bảng xếp hạng kỳ thi (issue #32): một kỳ thi ICPC và một kỳ thi IOI chạy từ lúc tạo tới lúc kết thúc, có đóng băng bảng xếp hạng, với khoảng 100 thí sinh. Script so bảng xếp hạng server trả về với kết quả tự tính theo luật.

Báo cáo cũng ghi kết quả chạy [`scripts/seed_demo.py`](../scripts/seed_demo.py) (dữ liệu demo: một kỳ thi ICPC dùng đề T-SQL, 6 sinh viên, một lớp học). Xem mục [Kiểm thử dữ liệu demo](#kiểm-thử-dữ-liệu-demo-seed_demopy).

**Tóm tắt kết quả:**

- `test_contest.py`: phần ICPC đạt hết. Phần IOI **không đạt 6 kiểm tra**, do server tính tổng điểm IOI theo luật ICPC (đếm số đề đúng và cộng phạt). Chi tiết ở mục [Lỗi tìm được](#lỗi-tìm-được).
- `seed_demo.py`: **đạt**. 25/25 bài nộp ra đúng kết quả dự kiến, bảng xếp hạng ICPC của kỳ thi demo đúng từng ô, lớp demo có đủ 6 sinh viên. Có 2 điểm cần lưu ý ở bảng điểm lớp, không phải lỗi của script.

---

## Script làm gì

1. **Chuẩn bị:** đăng nhập admin, tìm id của ba đề chấm được bằng SQLite:

   | Nhãn | Đề | Điểm IOI |
   | --- | --- | --- |
   | A | `engineering-staff-roster` | 100 |
   | B | `student-highest-gpa-by-class` | 200 |
   | C | `high-gpa-students` | 300 |

2. **Đăng ký N thí sinh** (mặc định 100), tên `kt<tháng ngày giờ phút>_001`, `_002`…
3. **Tạo hai kỳ thi** ICPC và IOI dùng ba đề trên, phạt 20 phút mỗi lần sai. Giờ bắt đầu lùi về 60 phút trước để điểm phạt lớn, dễ phân biệt. Giờ đóng băng và giờ kết thúc được tính theo số bài cần nộp, chỉ vài phút sau khi tạo.
4. **Thí sinh tham gia cả hai kỳ thi** và nộp bài theo kịch bản cố định (seed 32): đúng hoặc sai, trước hoặc sau giờ đóng băng. Kịch bản có đủ các trường hợp:
   - đúng ngay
   - sai rồi đúng
   - sai rồi bỏ qua
   - đúng sau đóng băng
   - sai trước, đúng sau đóng băng
   - sai sau đóng băng
   - đã đúng rồi nộp thêm
   - không nộp gì
5. **Trong lúc đóng băng:** lấy bảng xếp hạng dưới quyền sinh viên và dưới quyền admin, so với kết quả tự tính.
6. **Sau giờ kết thúc:** lấy bảng cuối dưới quyền sinh viên, so với kết quả tự tính.

**Luật dùng để tự tính** (dựa trên giờ nộp thật `created_at` server trả về):

- **Không tính là một lần nộp:** bài đang chờ chấm, `SyntaxError` (lỗi cú pháp) và `SystemError` (lỗi của bộ chấm). Các bài này không cộng phạt.
- **ICPC:** xếp theo số đề đúng (nhiều hơn đứng trước), rồi theo tổng phạt (ít hơn đứng trước). Phạt của một đề đúng = số phút từ lúc bắt đầu tới lần nộp đúng đầu tiên + số lần sai trước đó × 20 phút. Bài nộp sau khi đã đúng không tính.
- **IOI:** mỗi bài nộp được `points × số bộ test đúng / tổng số bộ test` (làm tròn xuống, Accepted = đủ điểm). Mỗi đề lấy điểm cao nhất; đủ điểm rồi thì bài nộp sau không tính. Tổng điểm = tổng điểm các đề, **không có phạt**. Xếp theo tổng điểm.
- **Đóng băng:** sinh viên không thấy kết quả của các đề có bài nộp sau giờ đóng băng (ô `frozen`). Tổng chỉ tính phần trước đóng băng: ICPC bỏ đề bị ẩn, IOI giữ điểm cao nhất đã có trước giờ đóng băng. Admin thấy đủ. Hết giờ thì mở hết.

Server tính lại cả dòng của thí sinh từ toàn bộ bài nộp, sắp theo giờ nộp, mỗi khi chấm xong một bài (`backend/sqljudge-server/src/scoring.rs`). Vì vậy kết quả không phụ thuộc bài nào được chấm xong trước.

Script cũng kiểm tra các trường hợp server phải từ chối (mục 3b và 7): nộp đề không thuộc kỳ thi, nộp bằng loại SQL kỳ thi không cho phép, nộp vào kỳ thi không tồn tại, nộp sau giờ kết thúc, và kỳ thi có mật khẩu (báo `requires_password`, sai hoặc thiếu mật khẩu thì không vào được).

## Các kiểm tra

Ba kiểm tra chung, chạy một lần:

| Kiểm tra | Nếu lỗi nghĩa là |
| --- | --- |
| Bài nộp được chấm đúng như kịch bản | Bộ chấm SQLite trả sai verdict |
| Không có bài nộp sát giờ đóng băng | Kết quả có thể nhập nhằng, chạy lại |
| Nộp được ít nhất 95% số bài | Server từ chối hoặc chấm quá chậm |

Các kiểm tra sau chạy cho **mỗi kỳ thi × 3 góc nhìn**: sinh viên lúc đóng băng, admin lúc đóng băng, bảng cuối.

| Kiểm tra | Nếu lỗi nghĩa là |
| --- | --- |
| Lấy được bảng xếp hạng | API standings lỗi hoặc bị chặn |
| `is_frozen` đúng | Server báo sai trạng thái đóng băng |
| Đúng danh sách thí sinh có bài nộp | Thiếu thí sinh, hoặc người không nộp vẫn có dòng |
| Kết quả từng đề của từng thí sinh đúng | Trạng thái, số lần nộp hoặc phạt (ICPC) của từng ô sai |
| Đóng băng ẩn đúng / không còn ô nào bị ẩn | Lộ kết quả sau đóng băng, hoặc ẩn khi không cần |
| Tổng điểm (và tổng phạt) đúng | Server cộng tổng sai |
| Thứ hạng sắp đúng thứ tự | Số hạng sai (kể cả đồng hạng), hoặc server sắp sai theo chính số liệu của nó |
| Thứ hạng khớp kết quả tự tính | Thứ tự xếp hạng khác với kết quả đúng theo luật |

---

## Kết quả chạy đủ 100 thí sinh (18/12/2026)

Chạy trên máy bằng docker compose, `python scripts/test_contest.py` (100 thí sinh), mã nguồn `main` `827d84f`: **60/60 kiểm tra đạt**.

| Số liệu | ICPC | IOI |
| --- | --- | --- |
| Bài nộp | 284 | 280 |
| Thí sinh có bài | 96 | 96 |
| Ô bị ẩn lúc đóng băng | 57 | 58 |
| Thời gian trả bảng xếp hạng (một lần gọi, máy local) | 5 ms | 4 ms |

Đã chấm 564/564 bài, không bỏ bài nào. Ba đề dùng để thử chấm bằng SQLite, nên lần chạy này **không** đo sức tải của SQL Server, cũng không phải của bản trên mạng.

Lần chạy đầu cùng ngày đạt 50/60 do script còn theo luật cũ. Đã sửa script theo hành vi hiện tại của server:

- Lúc đóng băng, sinh viên vẫn thấy đủ kết quả của chính mình.
- Người bằng nhau được đồng hạng (1, 1, 1, 4). Script chỉ kiểm tra đồng hạng khi bằng điểm và phạt, chưa đối chiếu thời điểm giải cuối.

---

## Kết quả lần chạy 30/11 và 04/12

Phần ICPC và các kiểm tra chung đều đạt. Các kiểm tra không đạt:

```text
  Không đạt:
    - IOI – sinh viên xem lúc đóng băng: tổng điểm (= tổng điểm các đề đúng), phạt = 0 đúng
    - IOI – sinh viên xem lúc đóng băng: thứ hạng khớp kết quả tự tính (người bằng điểm xếp thứ tự nào cũng được)
    - IOI – admin xem lúc đóng băng: tổng điểm (= tổng điểm các đề đúng), phạt = 0 đúng
    - IOI – admin xem lúc đóng băng: thứ hạng khớp kết quả tự tính (người bằng điểm xếp thứ tự nào cũng được)
    - IOI – bảng cuối (sinh viên xem): tổng điểm (= tổng điểm các đề đúng), phạt = 0 đúng
    - IOI – bảng cuối (sinh viên xem): thứ hạng khớp kết quả tự tính (người bằng điểm xếp thứ tự nào cũng được)
```

Kiểm tra "kết quả từng đề của từng thí sinh đúng" của IOI **đạt**. Như vậy trạng thái, số lần nộp và điểm của từng ô đều đúng; chỉ phần **cộng tổng** là sai.

---

## Lỗi tìm được

> **Đã sửa trên nhánh `contests/scoring-and-gate`:** cả ba lỗi dưới đây được sửa bằng cách dùng chung một hàm tính điểm theo `rule_type` cho lúc lưu và lúc che đóng băng. Có unit test trong `scoring.rs`.
>
> Chạy lại ngày 04/12/2026 trên máy (docker compose, Postgres) với `--students 20`: **60/60 kiểm tra đạt**, gồm toàn bộ phần IOI và các kiểm tra mới ở mục 3b và 7. 105 bài nộp được chấm, không bỏ bài nào; bảng xếp hạng trả về trong khoảng 5 ms. Nên chạy thêm một lần đủ 100 thí sinh trước demo.

### Lỗi 1: Tổng điểm IOI được tính theo luật ICPC khi lưu bảng xếp hạng


**Vị trí:** [`db.rs:2010-2017`](../backend/sqljudge-server/src/db.rs#L2010-L2017), trong hàm `upsert_contest_standing_on_submission`, chạy mỗi khi một bài nộp trong kỳ thi được chấm xong.

```rust
for cell in breakdown.values() {
    if cell.status == "accepted" {
        total_score += 1;                                          // luôn +1, kể cả IOI
        total_penalty_sec += i64::from(cell.penalty_minutes) * 60; // luôn cộng phạt, kể cả IOI
    }
}
```

**Mô tả:** đoạn cộng tổng không xét thể thức kỳ thi (`rule_type`). Với IOI, tổng điểm phải là tổng `cell.score`, tức `points` của các đề đúng, và phạt phải bằng 0. Server lại lưu số đề đúng và tổng phạt kiểu ICPC.

**Nên là:** total_score += (#Mức điểm từng câu hỏi)

Điểm từng ô thì đúng: [`db.rs:2001`](../backend/sqljudge-server/src/db.rs#L2001) có `entry.score = points`. Câu truy vấn ở đầu hàm cũng chưa lấy `rule_type` của kỳ thi, nên hàm không có thông tin để phân biệt.

**Ví dụ:** thí sinh đúng đề A (100 điểm) và C (300 điểm).

| | Tổng điểm | Phạt |
| --- | --- | --- |
| Đúng theo luật IOI | 400 | 0 |
| Server trả về | 2 | khác 0 (số phút tới lúc nộp đúng + phạt sai) |

**Ảnh hưởng:** sai số liệu được lưu trong bảng `contest_standings`. Mọi góc nhìn đọc từ bảng này đều sai: admin lúc đóng băng, bảng cuối, và cả giao diện.

### Lỗi 2: Bảng sinh viên thấy lúc đóng băng cũng tính lại tổng theo luật ICPC

**Mô tả:** khi che các ô sau đóng băng cho sinh viên, server tính lại tổng từ các ô còn hiện, và cũng đếm số đề đúng cộng phạt mà không xét `contest.rule_type`. Phần ẩn ô `frozen` vẫn đúng (kiểm tra "đóng băng ẩn đúng" của IOI đạt), chỉ phần tổng là sai.

**Lưu ý khi sửa:** chỉ sửa Lỗi 1 thì góc nhìn này vẫn sai, vì nó tự tính lại tổng chứ không dùng tổng đã lưu --> Sửa 2 phần 1 cái trong contest 1 cái trong db

### Lỗi 3: Thứ hạng IOI sai

**Vị trí:** thứ tự lấy từ `ORDER BY cs.total_score DESC, cs.total_penalty_sec ASC` ([`db.rs:1905`](../backend/sqljudge-server/src/db.rs#L1905)), và từ đoạn sắp xếp lại ở [`contests.rs:638-642`](../backend/sqljudge-server/src/routes/contests.rs#L638-L642) cho bảng đóng băng.

**Mô tả:** câu lệnh sắp xếp không sai. Nó chỉ sắp theo tổng điểm và phạt mà Lỗi 1 và 2 đã tính sai. Kết quả là xếp theo số đề đúng rồi theo phạt, thay vì theo tổng điểm. Ví dụ: thí sinh X chỉ đúng đề C (300 điểm), thí sinh Y chỉ đúng đề A (100 điểm) nhưng nộp sớm hơn. Theo luật IOI, X phải đứng trên Y. Server thấy cả hai đều "1 đề" nên so phạt, và xếp Y lên trên vì Y ít phạt hơn.

Kiểm tra "thứ hạng sắp đúng thứ tự" vẫn đạt vì nó chỉ xem server có sắp nhất quán theo chính số liệu của nó hay không. Sửa Lỗi 1 và 2 thì lỗi này cũng hết.

### Ghi chú về script

Kiểm tra "thứ hạng khớp kết quả tự tính" ([`test_contest.py:417-424`](../scripts/test_contest.py#L417-L424)) không truyền tham số `detail` cho `report.check`. Vì vậy khi không đạt, script chỉ in tên kiểm tra mà không in thứ tự mong đợi và thứ tự server trả. Nên bổ sung để lần sau dễ đọc lỗi hơn.

---

## Kiểm thử dữ liệu demo (`seed_demo.py`)

Chạy ngày 30/11/2026, trên máy bằng docker compose, với database mới (chưa có dữ liệu demo).

### Script làm gì

[`scripts/seed_demo.py`](../scripts/seed_demo.py) tạo dữ liệu demo qua API thật:

1. Tìm 5 đề T-SQL trong `problem-bank/`:

   | Nhãn | Đề |
   | --- | --- |
   | A | QLBH-01 Sản phẩm do Trung Quốc sản xuất |
   | B | QLBH-03 Đếm hóa đơn của khách vãng lai |
   | C | QLBH-05 Nước sản xuất có ít nhất 3 mức giá |
   | D | QLGV-02 Giáo viên không được phân công giảng dạy |
   | E | QLGV-05 Điểm thi CSDL ở lần thi sau cùng |

2. Tạo 6 sinh viên `sv_demo_01` … `sv_demo_06`, mật khẩu `SinhVienDemo@2026`.
3. Tạo kỳ thi ICPC `it004-thuc-hanh-demo`, dialect `mssql`, phạt 20 phút. Giờ bắt đầu lùi về 45 phút trước, kỳ thi kéo dài 21 ngày.
4. Mỗi sinh viên nộp vài bài lấy từ chính đề: `solution.sql` (phải Accepted) và các file trong `wrong/` (phải bị chấm sai). Các bài được chấm trên SQL Server thật.
5. Tạo lớp `IT004.DEMO` gồm 6 sinh viên, giảng viên `instructor_khanhvi`, rồi gắn lớp với kỳ thi. Server chưa có API tạo lớp, nên bước này ghi thẳng vào Postgres qua `docker compose exec postgres psql`.

Script đánh dấu `!!` cho bài nộp ra kết quả khác dự kiến, in `[DỪNG]` nếu không chạy tiếp được.

### Kết quả

| Kiểm tra | Kết quả |
| --- | --- |
| Script chạy hết, mã thoát 0, in `=== Xong ===` | Đạt |
| 6 tài khoản sinh viên được tạo | Đạt |
| Kỳ thi `it004-thuc-hanh-demo` được tạo | Đạt |
| 25 bài nộp ra đúng dự kiến: 15 Accepted (`solution.sql`), 10 WrongAnswer (`wrong/`), không có dòng `!!` | Đạt |
| Không có bài nào bị lớp chặn câu lệnh từ chối | Đạt |
| Lớp `IT004.DEMO` có 6 sinh viên và đã gắn với kỳ thi | Đạt |
| Bảng xếp hạng kỳ thi đúng luật ICPC (so tay, xem bảng dưới) | Đạt |
| `GET /api/v1/classes` có lớp `IT004.DEMO`, 6 sinh viên | Đạt |
| Bảng điểm lớp `GET /api/v1/classes/IT004.DEMO/grades`: số đề đúng, số bài nộp của từng sinh viên | Đạt (xem lưu ý) |

**Bảng xếp hạng kỳ thi demo** (sinh viên `sv_demo_02` xem, `is_frozen = false`):

| Hạng | Sinh viên | Số đề đúng | Phạt (phút) | Chi tiết (số lần nộp / phút phạt) |
| --- | --- | --- | --- | --- |
| 1 | sv_demo_01 | 5 | 265 | A 1/45, B 2/65, C 1/45, D 1/45, E 2/65 |
| 2 | sv_demo_04 | 4 | 182 | A 1/45, B 1/45, C 1/46, E 1/46 |
| 3 | sv_demo_02 | 3 | 155 | A 1/45, B 1/45, C 2/65; D sai 1 lần |
| 4 | sv_demo_03 | 2 | 110 | A 2/65, D 1/45; E sai 1 lần |
| 5 | sv_demo_06 | 2 | 112 | B 1/46, D 2/66 |
| 6 | sv_demo_05 | 1 | 46 | A 1/46; B sai 1 lần |

Đã đối chiếu tay với kịch bản trong script:

- Phạt mỗi đề đúng = số phút từ lúc bắt đầu (khoảng 45 phút) + 20 phút cho mỗi lần sai trước đó. Ví dụ đề B của `sv_demo_01`: 45 + 20 = 65.
- Tổng phạt bằng tổng các ô.
- `sv_demo_03` và `sv_demo_06` bằng số đề đúng, được xếp theo phạt ít hơn (110 < 112).
- Đề sai không cộng phạt.

---

## Cách chạy lại

### `seed_demo.py`

```powershell
python scripts/seed_demo.py
```

Lệnh này mất khoảng 2 phút. Chạy lại không tạo trùng: tài khoản đã có thì đăng nhập lại, kỳ thi đã có thì chỉ nộp những bài còn thiếu (thêm `--resubmit` để nộp lại tất cả), lớp đã có thì giữ nguyên. Kết quả đạt khi không có dòng `!!` hay `[DỪNG]` và cuối cùng in `=== Xong ===`.

### `test_contest.py`

Chạy trên máy bằng docker compose, theo [chay-tren-may.md](chay-tren-may.md). Không chạy lên server thật, vì script tạo nhiều tài khoản và vài trăm bài nộp.

```powershell
docker compose -f deploy/docker-compose.yml up -d --build
```

```powershell
python scripts/test_contest.py --students 20
```

Lệnh trên chạy nhanh, khoảng 6 phút. Bỏ `--students 20` để chạy đủ 100 thí sinh, khoảng 20 phút. Mật khẩu admin lấy từ `--admin-password`, biến môi trường `SQLJUDGE_ADMIN_PASSWORD`, hoặc `INITIAL_ADMIN_PASSWORD` trong `deploy/.env`.

**Mã thoát:** `0` = tất cả đạt, `1` = có kiểm tra không đạt, `2` = dừng giữa chừng.

**Sau khi sửa, kết quả mong đợi:** mọi kiểm tra IOI đều đạt, và bảng top IOI hiện tổng điểm dạng 100/200/300/… với phạt 0.
