# Azure SQL cho SQL Judge: gói miễn phí và ước tính mức dùng

Cập nhật: 22/11/2026

Tài liệu này gom mọi thông tin nhóm cần về Azure SQL: gói Azure for Students, gói Azure SQL Database miễn phí, cách tính mức dùng, và ước tính mức dùng mỗi tháng khi cho một lớp 20 sinh viên nộp bài T-SQL.

Ký hiệu ⚠ đánh dấu những chỗ là giả định hoặc chưa kiểm chứng. Cần xác nhận lại trên Azure Portal trước khi chốt.

---

## NOTE: 

Những nội dung ở đây do AI tóm tắt đã được kiểm tra, có thể tin đc.

Database của Azure sẽ được tạo sau vì đang xác thực student nên phải chờ một tí.

Sau khi tạo xong thì ai muốn mật khẩu thì lên tiếng. 

## 1. Hai gói miễn phí khác nhau

Có hai thứ hay bị nhầm với nhau:

| | Azure for Students | Azure SQL Database free offer |
| --- | --- | --- |
| Là gì | Gói tài khoản dành cho sinh viên | Ưu đãi riêng cho Azure SQL Database, dùng được trên mọi loại subscription (kể cả subscription sinh viên) |
| Giá trị | 100 USD tín dụng, dùng trong 12 tháng | Tối đa 10 database miễn phí cho mỗi subscription, có giới hạn hằng tháng |
| Thời hạn | 12 tháng, gia hạn mỗi năm nếu vẫn là sinh viên | Không hết hạn |
| Có trừ vào 100 USD không | — | Không, miễn là dùng trong hạn mức miễn phí |

Nhóm dùng **cả hai**: database miễn phí để chấm bài, và 100 USD làm phần dự phòng khi dùng quá hạn mức.

---

## 2. Azure for Students

- **Tín dụng:** 100 USD, dùng trong 12 tháng cho hầu hết dịch vụ Azure. Không dùng được cho Azure Marketplace.
- **Không cần thẻ tín dụng.** Không có gì tự động tính tiền. Khi hết tín dụng, các dịch vụ trả phí sẽ dừng.
- **Điều kiện:** sinh viên toàn thời gian, từ 18 tuổi, xác minh bằng email trường (`@gm.uit.edu.vn`). Có thể bị yêu cầu thêm thẻ sinh viên hoặc xác minh qua GitHub Education. Người từ 13 đến 17 tuổi chỉ có các dịch vụ miễn phí, không có 100 USD.
- **Gia hạn:** mỗi năm một lần, nếu vẫn còn là sinh viên.
- **Dịch vụ miễn phí kèm theo:** một số miễn phí 12 tháng theo hạn mức hằng tháng (Virtual Machines, SQL Database, Blob Storage…), một số luôn miễn phí. Các nguồn đưa ra số lượng khác nhau và Microsoft ghi rõ danh sách có thể thay đổi, nên cần xem trên trang chính thức.
- **Mỗi người một subscription:** 4 thành viên = 4 × 100 USD và 4 × 10 database miễn phí.
- ⚠ Một số người dùng báo rằng subscription sinh viên bị giới hạn vùng (region) được phép tạo tài nguyên. Nếu tạo database bị lỗi chính sách, hãy thử vùng khác (ví dụ Southeast Asia, East Asia).

---

## 3. Gói Azure SQL Database miễn phí

### 3.1. Hạn mức

Mỗi database miễn phí, **mỗi tháng**, được:

| Hạng mục | Hạn mức |
| --- | --- |
| Tính toán (compute) | **100.000 vCore-giây** |
| Dung lượng dữ liệu | 32 GB |
| Dung lượng sao lưu | 32 GB |

- Mỗi subscription tạo được **tối đa 10 database miễn phí**, mỗi database có hạn mức riêng như trên. Tổng cộng: **1.000.000 vCore-giây mỗi tháng** cho một subscription.
- Hạn mức **đặt lại vào ngày 1 mỗi tháng**. Phần chưa dùng không được cộng dồn sang tháng sau.
- Database chạy ở chế độ **serverless** (General Purpose): tự tạm dừng (auto-pause) khi không có ai dùng. Lúc tạm dừng thì **không tốn vCore-giây**.
- Tài liệu cũ (2023) nói chỉ được 1 database mỗi subscription. Tài liệu hiện tại của Microsoft ghi 10, nên theo con số 10.

### 3.2. Khi dùng hết hạn mức

Lúc tạo database phải chọn một trong hai:

| Lựa chọn | Hệ quả |
| --- | --- |
| **Tự tạm dừng đến tháng sau** (auto-pause until next month) | Không bao giờ mất tiền, nhưng database **không dùng được** cho đến hết tháng |
| **Tiếp tục dùng và trả phí** (continue using for additional charges) | Database vẫn chạy, phần vượt hạn mức trừ vào 100 USD tín dụng |

Với SQL Judge, nên chọn **tự tạm dừng** cho các database chấm bài thường ngày, để không bao giờ lỡ tiêu hết 100 USD. Chỉ bật "tiếp tục và trả phí" cho database dùng trong buổi thi hoặc buổi demo, khi không được phép dừng giữa chừng.

### 3.3. Theo dõi mức dùng

- Trên Azure Portal có metric **"Free amount remaining"** (số vCore-giây miễn phí còn lại).
- Microsoft khuyên đặt cảnh báo (alert) khi còn dưới **10.000 vCore-giây** (10% hạn mức).

---

## 4. Cách tính vCore-giây

**vCore-giây** = 1 nhân CPU chạy trong 1 giây.

Khi database đang thức, Azure tính tiền theo **mức lớn hơn** giữa:
- số vCore thực sự đang dùng, và
- mức vCore tối thiểu đã cấu hình (⚠ giả định **0,5 vCore**).

Vậy với mức tối thiểu 0,5 vCore:

> 100.000 vCore-giây ÷ 0,5 vCore = 200.000 giây ≈ **55,6 giờ thức mỗi database mỗi tháng**

Nếu tải nặng khiến database dùng 1 vCore, số giờ giảm còn khoảng **27,8 giờ**.

### 4.1. Hai khoản "ẩn" làm tốn giờ thức

1. **Khởi động lại:** bài nộp đầu tiên sau khi database tạm dừng phải chờ database thức dậy, khoảng 1 phút.
2. **Đuôi chờ (idle tail):** sau bài nộp cuối cùng, database vẫn thức (và vẫn tính tiền ở mức tối thiểu) trong suốt thời gian chờ tạm dừng rồi mới ngủ. ⚠ Giả định thời gian chờ tối thiểu là **15 phút**.

Ví dụ: một sinh viên nộp bài liên tục trong 2 phút rồi nghỉ. Database thức khoảng **1 + 2 + 15 = 18 phút**, không phải 2 phút.

Kết luận: **số lần database bị đánh thức quan trọng hơn số bài nộp.** Nhiều lượt dùng ngắn, rải rác tốn hơn nhiều so với một buổi dài.

### 4.2. Quy đổi nhanh (ở mức 0,5 vCore)

| Thời gian database thức | vCore-giây | % hạn mức một database |
| --- | --- | --- |
| 1 giờ | 1.800 | 1,8% |
| 1 buổi học 2 giờ (+ đuôi chờ) | ≈ 4.100 | ≈ 4% |
| 1 lượt tự luyện 30 phút (+ đuôi chờ) | ≈ 1.400 | ≈ 1,4% |
| 1 ngày thức liên tục 24 giờ | 43.200 | 43% |
| 55,6 giờ | 100.000 | 100% |

---

## 5. Ước tính mức dùng mỗi tháng cho một lớp 20 sinh viên

### 5.1. Giả định

| Hạng mục | Giả định |
| --- | --- |
| Lớp | 20 sinh viên |
| Buổi học trên lớp có dùng SQL Judge | 2 buổi/tuần × 2 giờ ≈ 9 buổi/tháng |
| Tự luyện ở nhà | Mỗi sinh viên 3 lượt/tuần × 30 phút, chủ yếu buổi tối (19h–24h) |
| Trước hạn nộp / trước kỳ thi | Thêm khoảng 2 tối cao điểm mỗi tháng |
| Nhóm phát triển tự thử nghiệm | 4 người, khoảng 20 giờ thức/tháng |
| Mức vCore | 0,5 vCore lúc bình thường; ⚠ có thể lên 1 vCore khi cả lớp nộp cùng lúc |
| Dữ liệu đề | Nhỏ (QLBH, QLGV), dưới 1 GB, không đáng kể so với 32 GB |

### 5.2. Cách A: dùng chung một database, hết thì chuyển sang database kế tiếp (khuyên dùng)

Bộ chấm đã chạy mỗi bài nộp trong một schema tạm riêng, nên một database phục vụ được cả lớp cùng lúc. Lúc này chỉ cần đếm **số giờ có ít nhất một người đang dùng**, không phải đếm theo từng người.

| Nguồn dùng | Giờ thức/tháng | vCore-giây |
| --- | --- | --- |
| Buổi học trên lớp (9 × 2,3 giờ, ở 1 vCore vì cả lớp nộp cùng lúc) | ≈ 21 | ≈ 75.000 |
| Tự luyện buổi tối (các lượt chồng lên nhau, trung bình ≈ 2,5 giờ thức/tối) | ≈ 75 | ≈ 135.000 |
| Tối cao điểm trước hạn nộp | ≈ 10 | ≈ 18.000 |
| Nhóm phát triển thử nghiệm | ≈ 20 | ≈ 36.000 |
| **Tổng (dự kiến)** | **≈ 126** | **≈ 264.000** |

Tức là khoảng **2,6 database miễn phí mỗi tháng**, còn dư hơn 7 database.

Ba kịch bản:

| Kịch bản | Giờ thức/tháng | vCore-giây | Số database miễn phí cần | Còn dư (trên 10) |
| --- | --- | --- | --- | --- |
| Thấp (chỉ dùng trên lớp + ít tự luyện) | ≈ 60 | ≈ 120.000 | ≈ 1,2 | ≈ 8,8 |
| **Dự kiến** | **≈ 126** | **≈ 264.000** | **≈ 2,6** | **≈ 7,4** |
| Cao (tự luyện nhiều, nhiều lúc chạy 1 vCore) | ≈ 250 | ≈ 675.000 | ≈ 6,8 | ≈ 3,2 |

Trần tối đa của 10 database: 1.000.000 vCore-giây ≈ **555 giờ thức** ở 0,5 vCore, tức khoảng **77% thời gian trong tháng (≈ 18,5 giờ/ngày)**. Lớp 20 người khó dùng hết mức này.

### 5.3. Cách B: mỗi cặp 2 sinh viên một database (10 database chạy song song)

Mỗi database phải tự trả đuôi chờ và lần khởi động riêng, và **cả 10 database đều thức trong mọi buổi học** vì cả lớp nộp cùng lúc.

Cho một cặp:

| Nguồn dùng | Giờ thức/tháng | vCore-giây |
| --- | --- | --- |
| Buổi học trên lớp (9 × 2,3 giờ) | ≈ 21 | ≈ 37.000 |
| Tự luyện (2 người × 3 lượt × 4,3 tuần ≈ 26 lượt × 0,75 giờ) | ≈ 19 | ≈ 35.000 |
| Tối cao điểm | ≈ 5 | ≈ 9.000 |
| **Tổng một cặp** | **≈ 45** | **≈ 81.000 (81% hạn mức)** |

Cả lớp: **≈ 810.000 vCore-giây**, gấp khoảng **3 lần** cách A cho cùng một lượng bài nộp. Cặp nào chăm luyện hơn mức giả định sẽ hết hạn mức trước cuối tháng và bị khóa đến tháng sau. Ngoài ra không còn database dư cho nhóm phát triển thử nghiệm.

### 5.4. So sánh

| | Cách A: dùng chung, lần lượt | Cách B: mỗi cặp một database |
| --- | --- | --- |
| vCore-giây/tháng (dự kiến) | ≈ 264.000 | ≈ 810.000 |
| Số database thực sự dùng | ≈ 3 | 10 |
| Rủi ro bị khóa giữa tháng | Rất thấp | Cao với cặp luyện nhiều |
| Cần sửa server | Có: khi một database hết hạn mức thì tự chuyển sang database kế tiếp (Huy làm) | Có: gán mỗi sinh viên vào một database |
| **Khuyên dùng** | **Có** | Không |

---

## 6. Nếu vượt hạn mức: chi phí ước tính

⚠ Giá tham khảo, cần kiểm tra lại trên [Azure Pricing Calculator](https://azure.microsoft.com/pricing/calculator/) cho đúng vùng đã chọn.

- Giá compute serverless General Purpose khoảng **0,000145 USD/vCore-giây** (≈ 0,52 USD/vCore-giờ).
- 100 USD tín dụng ≈ **690.000 vCore-giây** ≈ **380 giờ thức** ở 0,5 vCore.
- Ví dụ: vượt 50.000 vCore-giây (≈ 28 giờ thức) ≈ **7 USD**.

Nghĩa là ngay cả kịch bản cao, 100 USD vẫn đủ làm dự phòng cho nhiều tháng nếu chỉ bật "tiếp tục và trả phí" khi cần.

---

## 7. Hướng dẫn cài đặt đề xuất cho nhóm

1. Một thành viên kích hoạt **Azure for Students** bằng email trường.
2. Trên Azure Portal, tạo SQL Database, bấm **"Apply offer"** (áp dụng gói miễn phí) ở đầu trang tạo. Kiểm tra cấu hình là **General Purpose – Serverless**.
3. Khi tới mục hành vi lúc hết hạn mức, chọn **"Auto-pause until next month"**.
4. Ghi lại các thông số thật để thay cho giả định ⚠ trong tài liệu này: mức vCore tối thiểu, vCore tối đa, thời gian chờ tạm dừng.
5. Đặt **alert** trên metric **"Free amount remaining"** khi còn dưới 10.000 vCore-giây.
6. Tạo thêm database miễn phí khi cần (tối đa 10). Chuỗi kết nối chỉ đặt trong biến môi trường của Render và `.env` trên máy, **không commit vào repo**.
7. Cho chạy thật một tuần, xem metric để đối chiếu với ước tính ở mục 5, rồi cập nhật lại tài liệu này.
8. Buổi demo 14/12: dùng SQL Server trong Docker trên máy (đã có trong `deploy/docker-compose.yml`) làm phương án chính hoặc dự phòng, để không phụ thuộc Azure.

---

## 8. Những điểm cần kiểm chứng (⚠)

- [x] Mức vCore tối thiểu của database miễn phí có đúng là 0,5 không.
  - 23/11: đúng, **Min vCores = 0,5** (bộ nhớ 2,05–6 GB), Max vCores = 2, dữ liệu tối đa 32 GB, không bật zone redundant. Xem ở database `sqljudge-sandbox` → Settings → Compute + storage. Gói miễn phí: Applied, hết hạn mức thì tự tạm dừng đến tháng sau.
- [ ] Thời gian chờ tạm dừng tối thiểu có đúng là 15 phút không, và có chỉnh được không.
  - 23/11: trang Compute + storage của database miễn phí **không có ô Auto-pause delay**, nên không chỉnh được trên Portal. Có thể đang dùng mặc định 60 phút. Cần đo thực tế: ngừng dùng rồi xem bao lâu sau Status chuyển sang Paused.
- [x] vCore tối đa của database miễn phí là bao nhiêu (ảnh hưởng tới số bài chấm song song).
  - 23/11: mặc định **2 vCore** (General Purpose – Serverless, Standard-series Gen5, 32 GB), xem trên trang tạo database.
- [x] Subscription sinh viên có bị giới hạn vùng không; vùng nào gần Việt Nam tạo được.
  - 23/11: không thấy giới hạn vùng. Lần đầu Southeast Asia báo "Unable to retrieve the pricing configuration data for this region" (lỗi tạm thời), thử lại thì được. Korea Central cũng dùng được. Dự định tạo ở **Southeast Asia** (server `sqljudge`, database `sqljudge-sandbox`, resource group `sqljudge-rg`). **Chưa tạo được**: subscription Azure for Students của Trí đang bị vô hiệu hóa (`ReadOnlyDisabledSubscription`), chờ gia hạn.
- [ ] Giá vCore-giây ở vùng đã chọn.
- [ ] Mức dùng thật sau một tuần so với ước tính ở mục 5.

---

## 9. Thông tin kết nối và xác thực

Thông tin công khai trong nhóm (không phải bí mật):

| Mục | Giá trị |
| --- | --- |
| Resource group | `sqljudge-rg` |
| Server | `sqljudge.database.windows.net`, cổng 1433 |
| Database | `sqljudge-sandbox` |
| Vùng | Southeast Asia |
| Kiểu xác thực | SQL authentication |
| Người giữ tài khoản Azure | Trí |

**Mật khẩu và chuỗi kết nối không bao giờ ghi vào file này hay bất kỳ file nào được commit.**

- **Trên máy:** ghi vào `docs/azure-sql.local.md`. File `*.local.md` bị git bỏ qua. Ai cần thì tự tạo file này trên máy mình theo cùng mẫu.
- **Khi chạy server:** đặt vào biến môi trường `MSSQL_CONNECTION_STRING`, trong `deploy/.env` trên máy (đã bị git bỏ qua) hoặc trong mục Environment của Render.
- **Chia sẻ cho thành viên khác:** gửi riêng từng người (tin nhắn riêng, trình quản lý mật khẩu), không gửi vào nhóm chat chung.
- **Nếu lỡ commit hoặc gửi lộ mật khẩu:** đổi ngay trên Portal (SQL server → **Reset password**), rồi cập nhật lại biến môi trường ở mọi nơi.

Mẫu chuỗi kết nối (điền `<user>` và `<password>`):

```text
server=tcp:sqljudge.database.windows.net,1433;database=sqljudge-sandbox;user id=<user>;password=<password>;encrypt=true;TrustServerCertificate=false
```

---

## Nguồn

- [Azure for College Students – Offer Details (Microsoft)](https://azure.microsoft.com/en-us/pricing/offers/ms-azr-0170p)
- [How College Students Can Claim Free Azure Credits (Microsoft Tech Community)](https://techcommunity.microsoft.com/discussions/azure/how-college-students-can-claim-free-azure-credits-and-start-building-in-the-clou/4471767)
- [Azure for Students 2026: Credits, Eligibility & How to Apply](https://creditforstartups.com/students/azure-for-students)
- [Deploy Azure SQL Database for free (Microsoft Learn)](https://learn.microsoft.com/en-us/azure/azure-sql/database/free-offer)
- [Azure SQL Database free offer FAQ (Microsoft Learn)](https://learn.microsoft.com/en-us/azure/azure-sql/database/free-offer-faq)
- [Free tier database only lasts half the month (Microsoft Q&A)](https://learn.microsoft.com/en-gb/answers/questions/1616597/free-tier-database-only-lasts-half-the-month)
