"""Prepare and check HeyBay's December B2C pilot in Marketing Suite."""

import argparse
import json
from collections import Counter
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import Request, urlopen


PANEL = "http://127.0.0.1:3462"
TOKEN_FILE = Path.home() / "marketing-suite" / ".token"
SEEDS_FILE = TOKEN_FILE.parent / "data" / "seeds.json"
CAMPAIGN = "heybay_seeding_pilot"
ICT = timezone(timedelta(hours=7))
PILOT_START = datetime(2026, 12, 2, tzinfo=ICT).date()
CHECKPOINTS = (8, 15, 22, 29)
DRAFTS = (
    (
        2,
        "HB-NHOM-HANHLY",
        "fb_group",
        "Kiểm tra hành lý trước khi so giá vé",
        "Khi so hai vé cùng chuyến, nhớ xem giá đã gồm hành lý ký gửi chưa. Kiểm tra riêng hành lý xách tay, số kiện ký gửi và điều kiện đổi vé trên từng lựa chọn. Nếu cần đi cùng trẻ em hoặc mang thêm hành lý, nên hỏi trước để so tổng chi phí.",
    ),
    (
        4,
        "HB-NHOM-QUACANH",
        "fb_group",
        "Ba điều cần kiểm tra khi đặt vé có quá cảnh",
        "Khi đặt chuyến có quá cảnh, hãy xem hai chặng nằm trên cùng một vé hay vé tách, hành lý có chuyển thẳng hay phải nhận lại, và giờ nối chuyến có đủ cho việc đổi nhà ga hay làm thủ tục lại. Điều kiện quá cảnh phụ thuộc hành trình và giấy tờ của từng khách.",
    ),
    (
        5,
        "HB-VIDEO-SOGIA",
        "facebook_reels",
        "Video ngắn · Vé nào hợp túi tiền hơn?",
        "Mở đầu: Hai vé cùng chuyến, vì sao tổng tiền khác nhau? Cảnh 2: So cùng số khách, giờ bay và hành lý. Cảnh 3: Kiểm tra điều kiện đổi và giá cuối trước khi thanh toán. Kết: Gửi HeyBay lịch đi để team kiểm tra các lựa chọn.",
    ),
    (
        6,
        "HB-PAGE-GIOBAY",
        "facebook_page",
        "Chọn giờ bay theo lịch của cả nhà",
        "Nếu đi cùng gia đình, thử so giờ tới nơi thay vì chỉ nhìn giá vé. Tính thêm thời gian ra sân bay, chờ lấy hành lý và di chuyển về khách sạn. Nếu lịch linh động, gửi HeyBay hai khung giờ thuận tiện để team kiểm tra các lựa chọn.",
    ),
    (
        7,
        "HB-VIDEO-QUACANH",
        "facebook_reels",
        "Video ngắn · Nối chuyến có phải lấy lại hành lý?",
        "Mở đầu: Có vé nối chuyến chưa chắc hành lý đi thẳng. Cảnh 2: Tìm xem hai chặng trên cùng vé hay vé tách. Cảnh 3: Hỏi nơi nhận hành lý và có phải làm lại thủ tục hay không. Kết: Gửi HeyBay hành trình để kiểm tra theo từng vé.",
    ),
    (
        9,
        "HB-NHOM-DOINGAY",
        "fb_group",
        "So thêm ngày liền kề khi lịch linh động",
        "Nếu có thể đi sớm hoặc muộn một ngày, thử so ngày dự định với hai ngày liền kề. Xem chung giờ đến, thời gian di chuyển và chi phí phát sinh như thêm một đêm lưu trú. Ghi lại ngày đi và ngày về phù hợp trước khi chốt.",
    ),
    (
        11,
        "HB-PAGE-DOIVE",
        "facebook_page",
        "Đổi ngày bay cần kiểm tra những khoản nào?",
        "Nếu lịch dễ thay đổi, hãy xem vé có cho đổi ngày không và cần báo trước bao lâu. Khi hỏi chi phí, yêu cầu tách phí đổi và phần chênh giá giữa hai chuyến. Hai khoản này phụ thuộc vào vé và chuyến mới.",
    ),
    (
        13,
        "HB-VIDEO-GIOTOI",
        "facebook_reels",
        "Video ngắn · Chọn chuyến theo giờ tới nơi",
        "Mở đầu: Bạn cần tới nơi lúc mấy giờ? Cảnh 2: Xem giờ hạ cánh theo giờ địa phương. Cảnh 3: Cộng lấy hành lý và thời gian từ sân bay về điểm hẹn. Kết: Gửi HeyBay hai khung giờ bạn có thể đi để kiểm tra lựa chọn.",
    ),
    (
        16,
        "HB-NHOM-VETACH",
        "fb_group",
        "Cần hỏi gì trước khi ghép hai vé tách?",
        "Nếu đang ghép hai vé riêng, kiểm tra điểm nối có đổi sân bay hoặc nhà ga không. Hỏi nơi lấy hành lý và hạn làm thủ tục cho chặng sau. Đọc điều kiện của từng vé để biết phương án khi một chặng bị trễ.",
    ),
    (
        18,
        "HB-PAGE-GIADINH",
        "facebook_page",
        "Đặt vé gia đình cần chuẩn bị thông tin gì?",
        "Ghi trước tuyến, ngày đi và về, số người lớn, số trẻ và tuổi của trẻ vào ngày bay. Xác định ai cần hành lý ký gửi và khung giờ thuận tiện. Gửi thông tin để tư vấn qua inbox, giữ giấy tờ cá nhân trong kênh riêng khi nhân viên cần đối chiếu.",
    ),
    (
        20,
        "HB-VIDEO-VEDOAN",
        "facebook_reels",
        "Video ngắn · Gom thông tin khi đặt vé cho cả nhóm",
        "Mở đầu: Đặt cho cả nhóm, hỏi từng người gì trước? Cảnh 2: Chốt tuyến, ngày và khung giờ. Cảnh 3: Ghi số khách và nhu cầu hành lý để so tổng chi phí. Kết: Gửi HeyBay lịch đi và số khách để kiểm tra.",
    ),
    (
        23,
        "HB-NHOM-KHU-HOI",
        "fb_group",
        "So vé khứ hồi và hai vé một chiều",
        "Cùng một lịch đi và về, hãy so tổng tiền đã gồm hành lý cho cả hai chiều. Xem điều kiện đổi của từng phương án. Nếu bạn có thể đổi lịch chiều về, ghi rõ nhu cầu này khi hỏi vé.",
    ),
    (
        26,
        "HB-PAGE-FAQ",
        "facebook_page",
        "Ba câu nên hỏi trước khi chốt vé",
        "Tổng giá cho cả nhóm là bao nhiêu? Vé gồm hành lý gì? Nếu lịch thay đổi thì điều kiện đổi như thế nào? Gửi HeyBay tuyến, ngày đi và về, số khách và nhu cầu hành lý để team kiểm tra theo chuyến.",
    ),
    (
        28,
        "HB-VIDEO-CHECKVE",
        "facebook_reels",
        "Video ngắn · Kiểm tra gì trước khi thanh toán?",
        "Mở đầu: Dành vài giây soát vé trước khi thanh toán. Cảnh 2: Đọc lại tên, sân bay đi và đến, ngày và giờ. Cảnh 3: Xem số khách, hành lý và tổng tiền. Kết: Nếu cần đối chiếu chi tiết, nhắn HeyBay qua kênh chính thức.",
    ),
)


def draft_title(code, title):
    return f"[T12/2026] [{code}] {title}"


def heybay_drafts(request):
    return {item["title"]: item for item in request("seeds") if item["brand"] == "HeyBay"}


def prepare(request):
    brands = request("brands").get("brands", [])
    brand = next(b for b in brands if b.get("name") == "HeyBay")
    website = brand["website"].rstrip("/")
    if website != "https://heybay.vn":
        raise RuntimeError("Unexpected HeyBay website in the panel")

    existing = heybay_drafts(request)
    saved = {}
    created = 0
    for _, code, source, title, body in DRAFTS:
        title = draft_title(code, title)
        if title in existing:
            saved[code] = existing[title]["id"]
            continue
        query = urlencode({
            "utm_source": source,
            "utm_medium": "organic_social",
            "utm_campaign": CAMPAIGN,
            "utm_content": code.lower(),
        })
        first_comment = (
            f"HeyBay hỗ trợ kiểm tra lựa chọn theo tuyến và ngày đi. "
            f"Nếu nhắn qua Zalo, ghi thêm mã {code} để team biết bạn xem bài nào. "
            f"{website}/?{query}"
        )
        if source == "facebook_reels":
            tiktok_query = urlencode({
                "utm_source": "tiktok",
                "utm_medium": "organic_social",
                "utm_campaign": CAMPAIGN,
                "utm_content": f"{code.lower()}-tt",
            })
            first_comment += f"\n\nBản TikTok dùng mã {code}-TT và link {website}/?{tiktok_query}"
        result = request("seeds", {
            "brand": "HeyBay",
            "title": title,
            "body": f"{body}\n\nMình là bên HeyBay. Bạn cần kiểm tra vé thì nhắn giúp mình tuyến bay, ngày đi và số khách.",
            "share_url": "",
            "images": [],
            "first_comment": first_comment,
        })
        saved[code] = result["id"]
        created += 1

    live_ids = {item["id"] for item in request("seeds")}
    disk_ids = {item["id"] for item in json.loads(SEEDS_FILE.read_text(encoding="utf-8"))}
    if len(set(saved.values())) != len(DRAFTS) or not set(saved.values()) <= live_ids & disk_ids:
        raise RuntimeError("One or more drafts could not be verified in the library and on disk")
    return {"created": created, "verified": len(saved), "codes": list(saved)}


def status(request, today):
    drafts = heybay_drafts(request)
    planned_titles = {draft_title(code, title): code for _, code, _, title, _ in DRAFTS}
    seed_codes = {row["id"]: planned_titles[title] for title, row in drafts.items() if title in planned_titles}
    campaigns_file = SEEDS_FILE.with_name("campaigns.json")
    campaigns = json.loads(campaigns_file.read_text(encoding="utf-8"))
    pilot_items = Counter()
    pilot_campaigns = 0
    posted_codes = set()
    for campaign in campaigns:
        code = seed_codes.get(campaign.get("seed_id"))
        if not code:
            continue
        pilot_campaigns += 1
        for item in campaign.get("items", []):
            item_status = item.get("status", "unknown")
            if item_status == "da_dang" and item.get("post_url", "").startswith("https://"):
                pilot_items["posted_with_url"] += 1
                posted_codes.add(code)
            elif item_status != "queued" or campaign.get("status") != "da_huy":
                pilot_items[item_status] += 1

    elapsed = (today - PILOT_START).days
    due_codes = [code for day, code, *_ in DRAFTS if 0 <= elapsed and day - 2 <= elapsed]
    return {
        "date_ict": today.isoformat(),
        "drafts_available": len(seed_codes),
        "drafts_planned": len(DRAFTS),
        "missing_drafts": [code for code in planned_titles.values() if code not in seed_codes.values()],
        "today_drafts": [code for day, code, *_ in DRAFTS if day - 2 == elapsed],
        "due_without_panel_receipt": [code for code in due_codes if code not in posted_codes],
        "pilot_campaigns_in_panel": pilot_campaigns,
        "pilot_items_in_panel": dict(pilot_items),
        "checkpoint_today": today.year == 2026 and today.month == 12 and today.day in CHECKPOINTS,
        "final_report_today": today == datetime(2026, 12, 30, tzinfo=ICT).date(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--status", action="store_true", help="Read only. Report today's drafts and panel receipts.")
    args = parser.parse_args()
    token = TOKEN_FILE.read_text(encoding="utf-8").strip()

    def request(route, payload=None):
        url = f"{PANEL}/api/{route}?{urlencode({'token': token})}"
        data = json.dumps(payload).encode("utf-8") if payload is not None else None
        req = Request(url, data=data, headers={"Content-Type": "application/json"})
        with urlopen(req, timeout=8) as response:
            return json.load(response)

    result = status(request, datetime.now(ICT).date()) if args.status else prepare(request)
    print(json.dumps(result))


if __name__ == "__main__":
    main()
