# Trang Ôn thi lý thuyết (`/on-thi`)

Tài liệu cho cả nhóm. Đọc file này trước khi nhận một issue liên quan tới Ôn thi (#54, #55, #56, #59, #60, #62) hoặc trước khi sửa các file bên dưới. Người làm chính: KVi.

## 1. Trang này làm gì

Phần Ôn thi giúp sinh viên ôn ba dạng bài lý thuyết của môn Cơ sở dữ liệu. Ba dạng này không viết bằng SQL nên trang Luyện tập không chấm được:

| Phần | Đường dẫn | Sinh viên làm gì | Chấm ở đâu | Kết quả có lưu không |
| --- | --- | --- | --- | --- |
| Đại số quan hệ | `/on-thi` (mặc định) | Viết biểu thức σ, π, ⋈, ÷… theo ký hiệu chương 3 | **Server**, như một bài SQL bình thường | Có, là bài nộp thường |
| Phụ thuộc hàm | `/on-thi?phan=pth` | Tìm bao đóng, khoá, dạng chuẩn, phủ tối thiểu | Trên trình duyệt | Chưa (#56) |
| Sơ đồ ER | `/on-thi?phan=er` | Vẽ sơ đồ thực thể – mối kết hợp (ký hiệu Chen) theo đề | Trên trình duyệt | Chỉ bản nháp trên máy (#56, #60) |

Menu "Ôn thi" nằm ở thanh trên cùng. Trang làm bài của mọi đề có tag `dai-so-quan-he` có thêm đường dẫn "Làm đề này bằng đại số quan hệ ở trang Ôn thi →".

## 2. Đại số quan hệ

### Luồng chạy

```
Sinh viên gõ biểu thức
        │  (trên trình duyệt) frontend/src/lib/relalg.ts dịch sang T-SQL
        ▼
Câu T-SQL dạng WITH … (mỗi phép là một CTE) SELECT DISTINCT …
        │
        ├─ Chạy thử → POST /api/v1/problems/:slug/run   (bộ dữ liệu công khai)
        └─ Nộp bài  → POST /api/v1/submissions           (công khai + bộ ẩn, như bài SQL)
```

Điểm quan trọng: **server không biết gì về đại số quan hệ**.

- Server chỉ nhận câu T-SQL đã dịch, rồi chấm bằng `solution.sql` và các bộ ẩn của đề, như mọi bài khác.
- Nội dung bài nộp gồm:
  - dòng đầu `-- Đại số quan hệ:`;
  - các dòng biểu thức gốc, đã comment lại;
  - câu SQL dịch ra.

  Ở trang Bài nộp, giáo viên đọc được cả biểu thức gốc.
- Bài nộp quá 64 KB (`MAX_SOURCE_CODE_BYTES` của server) thì giao diện bỏ phần comment. Riêng câu SQL đã quá 64 KB thì giao diện báo lỗi, không gửi.

### Trình dịch `relalg.ts`

- Hàm chính:
  - `compileRelAlg(source, schema)` trả về `{ ok: true, sql, columns, steps, warnings }`, hoặc `{ ok: false, error: { message, line, col } }`;
  - `schemaFromMetadata(...)` lấy lược đồ từ API cấu trúc CSDL của đề.
- Ký hiệu:
  - nhận σ π ρ ⋈ ⟕ ⟖ ⟗ × ÷ ∩ ∪ − ℑ (gom nhóm) và phép gán `T ← …`;
  - gõ kiểu ASCII/LaTeX cũng được (`\sigma`, `<-`…); ô soạn tự đổi `<-`, `<=`… thành ký hiệu.
- Độ ưu tiên: σ π ρ ℑ > ⋈ × ÷ > ∩ > ∪ −.
- Cách dịch:
  - phép chia thành `NOT EXISTS` lồng hai lần;
  - ngày thành chuỗi `'yyyymmdd'`;
  - kết quả cuối có `DISTINCT`, vì đại số quan hệ làm việc trên tập hợp.
- Tab **Từng bước** chạy riêng từng phép gán, để sinh viên xem quan hệ trung gian. Tab **SQL** hiện câu dịch ra. Câu này được dịch ngay khi gõ, chưa gửi lên server.

### Đề

- Đề đại số quan hệ là đề bình thường trong `problem-bank/problems/`, có **tag `dai-so-quan-he`**. Trang Ôn thi tự lấy mọi đề có tag này, sắp theo mã đề.
- Hiện có 7 đề trên CSDL Quản lý giáo vụ: `qlgv-ds01-…` đến `qlgv-ds07-…`.
- Thêm đề mới (việc của #55):
  1. Viết đề theo [dinh-dang-de.md](dinh-dang-de.md). `solution.sql` viết bằng T-SQL như đề thường, kèm vài `wrong/*.sql`.
  2. Thêm `dai-so-quan-he` vào `tags` trong `problem.toml`.
  3. Đề bài nên nói rõ cột kết quả, vì phép π quyết định tên cột.
  4. Chạy `python scripts/check_problem_bank.py <slug>`, rồi khởi động lại server để nạp đề.
- **Sân tập** (không chọn đề): viết tự do trên CSDL Quản lý giáo vụ. Chạy thử mượn bộ công khai của một đề trên CSDL đó.
- Lưu ý với #54: ở 5/7 đề, bộ ẩn QLGV hiện cho kết quả giống bộ công khai, nên bài chép cứng đáp án vẫn có thể lọt.

## 3. Phụ thuộc hàm

- Toàn bộ chạy trên trình duyệt, không gọi server. Thư viện: `frontend/src/lib/fd.ts`.
  - `FdSystem` có `closure`, `keys` (theo tập nguồn TN / tập trung gian TG), `normalForm` (1NF → BCNF), `minimalCover`, `equivalent`, `checkMinimalCover`.
  - `generateExercise(seed, kind)` sinh đề theo số seed, nên cùng một seed luôn ra cùng một đề.
  - `checkAnswer` chấm đáp án; giao diện hiện thêm lời giải từng bước.
- Tham số trên URL:
  - `dang=closure | keys | normal-form | minimal-cover`;
  - `so=<seed>`: gửi đường dẫn này cho bạn là bạn làm đúng đề đó;
  - `tu-nhap=1`: sinh viên tự nhập lược đồ và tập phụ thuộc hàm.
- Chưa lưu điểm và chưa có bộ đề cố định. Cả hai là việc của Trí ở #56.

## 4. Sơ đồ ER

- Trình vẽ ở `frontend/src/components/onthi/ErPractice.tsx`, thư viện ở `frontend/src/lib/er.ts`.
  - Ký hiệu Chen: thực thể yếu viền đôi, mối kết hợp xác định thực thể yếu viền đôi.
  - Bản số `(min,max)` ghi cạnh thực thể.
  - Thuộc tính khoá gạch chân, đa trị viền đôi, dẫn xuất nét đứt.
- Có thêm–sửa–xoá, kéo thả, hoàn tác/làm lại (Ctrl+Z / Ctrl+Y), phóng to (Ctrl+lăn chuột), xếp lại tự động.
- Mô hình còn có dạng văn bản (tab **Văn bản**), dùng để viết đáp án:

  ```
  ENTITY NHANVIEN|NV: MANV*, HOTEN, {SODT}, /TUOI
  WEAK ENTITY THANNHAN: TENTN*, NGSINH, QUANHE
  IDENTIFYING REL CO|CUA: NHANVIEN(0,n), THANNHAN(1,1)
  REL THI|DUTHI: HOCVIEN(0,n), MONHOC(0,n); NGTHI, DIEM
  ```

  Ký hiệu:
  - `X*` là khoá; trên thực thể yếu thì là khoá bộ phận;
  - `{X}` là đa trị, `/X` là dẫn xuất;
  - phần sau `;` là thuộc tính của mối kết hợp;
  - một tên có nhiều cách gọi thì ghi `TEN1|TEN2`, sinh viên dùng tên nào cũng được tính đúng.
- **Chấm** (tab **Kiểm tra**): `gradeEr(bàiLàm, đápÁn)` so từng phần: thực thể, khoá, thuộc tính, mối kết hợp, bản số.
  - So tên không phân biệt dấu, hoa thường, ký tự đặc biệt.
  - Mối kết hợp được so theo cặp thực thể, nên sinh viên đặt tên mối kết hợp khác vẫn được tính.
- **Chuyển sang lược đồ quan hệ** (tab **Quan hệ**): `toRelational` ánh xạ ER sang bảng.
  - Thực thể yếu mang thêm khoá của thực thể chủ.
  - Mối kết hợp 1-n hoặc 1-1 thành khoá ngoại.
  - Mối kết hợp n-n hoặc nhiều ngôi thành bảng mới.
  - Thuộc tính đa trị thành bảng riêng; thuộc tính dẫn xuất bị bỏ, có ghi chú.
- **Đề**: 8 đề `ER01`–`ER08` nằm ngay trong code (`frontend/src/lib/er-exercises.ts`). Mỗi đề có đề bài và đáp án viết bằng dạng văn bản ở trên.
  - Thêm đề tạm thời: thêm một phần tử vào `ER_EXERCISES`, và thêm kiểm tra vào `frontend/tests/er.test.ts` (đáp án tự chấm phải đạt 100%).
  - Lâu dài, đề ER sẽ chuyển vào `problem-bank/er/`, chấm trên server và soạn được ở trang soạn đề (#60).
- Bản nháp lưu trong `localStorage` (`er-draft:<slug>`), chỉ có trên máy đó.

## 5. Bản đồ file

| File | Vai trò |
| --- | --- |
| `frontend/src/app/(portal)/on-thi/page.tsx` | Trang `/on-thi`, chọn phần theo `?phan=` |
| `frontend/src/components/onthi/RelAlgPractice.tsx` | Danh sách đề, sân tập, các tab Đề / Lược đồ / Ký hiệu và Kết quả / Từng bước / SQL |
| `frontend/src/components/onthi/RaEditor.tsx` | Ô soạn đại số quan hệ: số dòng, thanh ký hiệu, Ctrl+Enter chạy, Ctrl+Shift+Enter nộp |
| `frontend/src/components/onthi/FdPractice.tsx` | Phần phụ thuộc hàm |
| `frontend/src/components/onthi/ErPractice.tsx` | Phần sơ đồ ER |
| `frontend/src/lib/relalg.ts`, `fd.ts`, `er.ts`, `er-exercises.ts` | Thư viện của ba phần. Không phụ thuộc React, nên test được bằng `tsx` |
| `frontend/src/components/Splitter.tsx` | Thanh kéo đổi kích thước khung; dùng cả ở trang làm bài thường |
| `frontend/src/app/globals.css` | Khối `/* ---------- Ôn thi lý thuyết ---------- */` (class `.onthi-*`, `.ra-*`, `.er-*`) |
| `problem-bank/problems/qlgv-ds0*` | 7 đề đại số quan hệ |

Dữ liệu chỉ lưu trên máy (`localStorage`):

| Khoá | Nội dung |
| --- | --- |
| `ra-draft:<slug>` | Bản nháp đại số quan hệ |
| `er-draft:<slug>` | Bản nháp sơ đồ ER |
| `ra-rong-trai`, `ra-cao-editor`, `er-rong-trai`, `er-rong-phai` | Kích thước các khung |

## 6. Chạy và kiểm thử

- Chạy trên máy theo [chay-tren-may.md](chay-tren-may.md). Phần phụ thuộc hàm và sơ đồ ER chạy được cả khi không có server. Phần đại số quan hệ cần server và SQL Server để chạy thử và nộp.
- Test thư viện: `cd frontend && npm test`. Lệnh này chạy `qa-verification`, `relalg.test`, `fd.test` và `er.test`. Sửa `relalg.ts`, `fd.ts` hay `er.ts` thì phải thêm test tương ứng.
- Typecheck: `npx tsc --noEmit`.
- Thử bằng tay (gợi ý cho #62):
  - nộp một biểu thức đúng và một biểu thức sai cho mỗi đề `qlgv-ds0*`;
  - thử phép chia, outer join, gom nhóm ℑ, chuỗi phép gán dài;
  - thử chế độ tối và màn hình điện thoại (khoảng 420px).

## 7. Việc đang mở

| Issue | Người làm | Việc |
| --- | --- | --- |
| #54 | Huy | Sửa bộ ẩn QLGV để khác bộ công khai |
| #55 | Thịnh | Thêm đề đại số quan hệ (QLBH và QLGV) |
| #56 | Trí | Lưu kết quả phụ thuộc hàm và sơ đồ ER lên server, bộ đề cố định |
| #59 | Huy | Đưa tag `except` (và có thể `dai-so-quan-he`) vào danh mục chủ đề |
| #60 | Huy, Thịnh | Đề ER vào `problem-bank/er/`, chấm ER trên server, loại đề ER ở trang soạn đề |
| #62 | Huy | Test chéo và soi lỗi phần Ôn thi |

## 8. Những chỗ dễ nhầm

- **Đề đại số quan hệ vẫn là đề SQL.** Đề này hiện cả ở trang Luyện tập và chấm y hệt đề SQL. Sinh viên có thể làm bằng SQL ở trang Luyện tập, hoặc bằng đại số quan hệ ở trang Ôn thi.
- **Không có endpoint riêng cho Ôn thi.** Mọi thứ phía server dùng lại API có sẵn: danh sách đề, cấu trúc CSDL, chạy thử, nộp bài. Muốn lưu kết quả phụ thuộc hàm hay ER thì phải thêm API mới (#56).
- **Bài nộp đại số quan hệ cũng đi qua phần phát hiện bài giống nhau,** như bài SQL. Câu SQL do máy dịch có cấu trúc rất đều (mỗi phép một CTE), nên khi xem báo cáo, hãy đọc phần biểu thức gốc trong comment để đánh giá.
- **Đổi định dạng đáp án ER** (`parseEr`/`printEr`) thì phải sửa cả 8 đề trong `er-exercises.ts` và chạy lại `er.test`.
