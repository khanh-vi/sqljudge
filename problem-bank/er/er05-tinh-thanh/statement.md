Vẽ sơ đồ ER cho phần mô tả sau. Chú ý bản số (min,max) ở các mối kết hợp một – một.

- Mỗi **tỉnh** (TINH) có mã tỉnh (MATINH, duy nhất) và tên tỉnh (TENTINH).
- Mỗi **thành phố** (THANHPHO) có mã thành phố (MATP, duy nhất), tên (TENTP), diện tích (DIENTICH). Mỗi thành phố thuộc đúng một tỉnh; mỗi tỉnh có ít nhất một thành phố.
- Mỗi tỉnh có đúng một tỉnh lỵ là một thành phố; một thành phố là tỉnh lỵ của nhiều nhất một tỉnh.
- Mỗi **công dân** (CONGDAN) có số căn cước (CCCD, duy nhất), họ tên (HOTEN), ngày sinh (NGSINH) và thường trú ở đúng một thành phố. Thành phố có thể chưa có công dân nào trong hệ thống.
- Mỗi **hộ chiếu** (HOCHIEU) có số hộ chiếu (SOHC, duy nhất), ngày cấp (NGCAP), ngày hết hạn (NGHETHAN) và được cấp cho đúng một công dân. Hệ thống chỉ lưu hộ chiếu đang dùng, nên mỗi công dân có nhiều nhất một hộ chiếu.

Sau khi vẽ, xem tab Quan hệ: khoá ngoại của mỗi mối kết hợp 1-1 nằm ở bảng nào, vì sao?
