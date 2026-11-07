"""Các verdict (kết quả chấm). Dùng chung cho judge core và Django models."""

PENDING = "PD"
JUDGING = "JG"
ACCEPTED = "AC"
WRONG_ANSWER = "WA"
TIME_LIMIT = "TLE"
OUTPUT_LIMIT = "OLE"
RUNTIME_ERROR = "RE"
INTERNAL_ERROR = "IE"

LABELS = {
    PENDING: "Đang chờ",
    JUDGING: "Đang chấm",
    ACCEPTED: "Chính xác",
    WRONG_ANSWER: "Sai kết quả",
    TIME_LIMIT: "Quá thời gian",
    OUTPUT_LIMIT: "Quá nhiều dòng",
    RUNTIME_ERROR: "Lỗi SQL",
    INTERNAL_ERROR: "Lỗi hệ thống",
}

FINAL = {ACCEPTED, WRONG_ANSWER, TIME_LIMIT, OUTPUT_LIMIT, RUNTIME_ERROR, INTERNAL_ERROR}
