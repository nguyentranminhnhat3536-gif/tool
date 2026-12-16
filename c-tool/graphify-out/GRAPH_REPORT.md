# Graph Report - TOOL  (2026-12-03)

## Corpus Check
- 213 files · ~325,254 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 131 file(s) not represented in the graph (top: .log 36, .bat 15, (none) 14)
- WARNING: 131 of 344 files seen (38%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 2989 nodes · 8444 edges · 141 communities (104 shown, 37 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 364 edges (avg confidence: 0.85)
- Token cost: 578,268 input · 0 output

## Community Hubs (Navigation)
- Panel Rust: API chính
- Panel Rust: cầu nối Python
- Acc Manager: kho acc & phiên
- Script deploy & thư viện chuẩn
- Crawler worker: lọc & làm giàu lead
- Cầu nối Extension (Rust)
- Panel Rust: job & scheduler
- HeyBay Autopilot
- Backlink Manager
- Nuôi Fanpage: database
- Group Finder (Rust)
- Seed Poster (Rust)
- Warm Engage: tương tác
- Smart Commenter & kịch bản seeding
- Nuôi Fanpage: app Streamlit
- Inbox Hub
- Extension: quét feed
- Ext Ubuntu Worker (clone)
- Nuôi Fanpage: lõi & cấu hình
- Acc Manager: CDP & fingerprint
- Web Crawler (Rust)
- Cào công ty B2B
- Đồng bộ Google Sheet
- Extension: scan.js săn khách
- Nuôi Fanpage: đăng bài FB
- FB Crawler Rust: lead HeyBay
- Panel Rust: chiến dịch & warm
- Khôi phục via & test CDP
- Apps Script Sheet seeding
- AI Pool router
- Nuôi Fanpage: nurture & an toàn
- Nuôi Fanpage: publisher & test
- Crawler worker: API app
- Warm Engage: kế hoạch nuôi
- Fanpage Post Watcher
- Crawler: Playwright engine
- Nuôi Fanpage: Suite bridge
- FB Crawler Rust: tuổi bài & relay
- HeyBay push Sheet & hàng chờ bài
- FB Crawler Rust: test lọc bài
- HeyBay Seeding Tracker
- Panel Rust: tool job & GSheet
- FB Crawler Rust: bộ lọc
- SEO Tool: Keyword Lab
- SEO Tool: audit & gợi ý
- WP SEO Auto-fix
- Manifest extension
- Acc Manager: relay & liveness
- Extension: popup
- CI Nuôi Fanpage
- Tài liệu Nuôi Fanpage
- Graph API client
- Panel Rust: dedup lead
- Panel Rust: profile & proxy
- Audit Sheet: build.mjs
- Extension: parse bài FB
- SEO Suite Pro
- Kế hoạch KPI +10% B2B
- SEO Tool: plugins
- SEO đối thủ
- HeyBay bait harvest
- Nuôi Fanpage: lịch đăng
- Panel Rust: tạo chiến dịch
- SEO Tool: trust & JSON-LD
- Nuôi Fanpage: trình duyệt
- Caption Studio
- Nuôi Fanpage: Playwright worker
- Extension: tùy chọn
- Tài liệu Acc Manager & Warm
- Panel Rust: đăng nhập từ xa
- Kế hoạch SEO/GEO HeyBay
- Pilot seeding 4 tuần
- SEO Tool: interlink
- Extension: net-hook GraphQL
- Share engine (pilot)
- Crawler: facebook-scraper engine
- FB Crawler Rust: xuất lead CSV
- Panel UI: tab Seeding
- SEO Tool: content audit
- SEO Tool: schema JSON-LD
- Plan seeding 30 ngày & chi phí
- Điều chỉnh plan seeding
- SEO Tool: striking distance
- Extension: post-actions
- Nuôi Fanpage: logger
- Panel Rust: bộ nhóm
- Panel: post-actions.js
- Báo cáo chi phí KPI 10%
- Tương tác bài đăng: content
- Tương tác bài đăng: manifest
- Chiến dịch tương tác B2B T12
- FB Crawler Rust: vào nhóm & feed
- Panel UI: cào FB & tự động hóa
- Panel UI: Inbox
- Setup nháp HeyBay tháng 12
- Patch note membersfix
- FB Crawler Rust: khóa bài & ứng viên
- Panel UI: Fanpage & Pool
- Panel UI: SEO & web
- Panel UI: Dàn acc & Tìm group
- Panel UI: Nuôi acc & chiến dịch
- Panel Rust: chặn tài khoản
- Panel UI: tool jobs
- Panel UI: điều hướng & jobs
- Panel UI: tổng quan & proxy
- Spec Marketing Suite
- Audit UI: preview server
- Script vào nhóm FB
- Tương tác bài đăng: popup
- Resolve link nhóm
- Regression script
- Script chạy crawler 29/11
- Remote browser script
- Remote browser theo acc
- SEO Tool: IndexNow
- Watchdog script
- Cài đặt Nuôi Fanpage
- Chạy Nuôi Fanpage
- Cài WSL
- Khởi động local
- Dừng local
- Crate fb-group-crawler
- Crate group-finder
- Crate marketing-suite
- Package nuoi-kenh-facebook-pro
- Crate seed-poster
- Crate seo-tool
- Crate warm-engage
- Crate web-crawler

## God Nodes (most connected - your core abstractions)
1. `AppState` - 80 edges
2. `Database` - 58 edges
3. `run()` - 58 edges
4. `get_db()` - 45 edges
5. `now_s()` - 43 edges
6. `data_dir()` - 40 edges
7. `do_run()` - 35 edges
8. `post()` - 34 edges
9. `Store` - 28 edges
10. `SafetyGuard` - 28 edges

## Surprising Connections (you probably didn't know these)
- `Tài khoản Facebook và proxy (20 acc, 3-5 proxy)` --semantically_similar_to--> `Proxy IP riêng mỗi tài khoản, via cổ`  [INFERRED] [semantically similar]
  outputs/heybay-kpi-revenue/Bao-cao-chi-phi-dat-KPI-10-phan-tram-HeyBay.pdf → BAO-CAO-HEYBAY/Plan-Seeding-HeyBay-Gui-Chi.html
- `Chi phí tool đã có trong dự toán (425-615k tháng đầu, 225-375k sau)` --semantically_similar_to--> `Dự toán 2 phương án (0-100k và 300-500k/tháng)`  [INFERRED] [semantically similar]
  outputs/heybay-kpi-revenue/Bao-cao-chi-phi-dat-KPI-10-phan-tram-HeyBay.pdf → BAO-CAO-HEYBAY/Plan-Seeding-HeyBay-Gui-Chi.html
- `Mục tiêu tăng 10% doanh thu khách doanh nghiệp (thêm 1,0-1,2 tỷ/tháng)` --semantically_similar_to--> `Mục tiêu tăng ít nhất 10% booking B2C đã chốt`  [INFERRED] [semantically similar]
  outputs/heybay-kpi-10/Ke-hoach-KPI-10-doanh-thu-B2B.md → BAO-CAO-HEYBAY/Ke-Hoach-Pilot-Seeding-HeyBay.html
- `KPI cấp công ty: kỳ gốc 10/11/12 tỷ tới mục tiêu 11/12,1/13,2 tỷ` --semantically_similar_to--> `Mục tiêu tăng 10% doanh thu khách doanh nghiệp (thêm 1,0-1,2 tỷ/tháng)`  [INFERRED] [semantically similar]
  outputs/heybay-kpi-revenue/Bao-cao-chi-phi-dat-KPI-10-phan-tram-HeyBay.pdf → outputs/heybay-kpi-10/Ke-hoach-KPI-10-doanh-thu-B2B.md
- `request()` --indirect_call--> `token()`  [INFERRED]
  scripts-setup/setup_heybay_december.py → marketing-suite-local/marketing-suite/acc-manager/acc_manager/panel.py

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Pipeline seeding nhiều nick: auto share, comment, tung hứng, theo dõi** — bao_cao_heybay_plan_seeding_heybay_gui_chi_auto_seeding_graph_api, bao_cao_heybay_kich_ban_seeding_tung_hung_kich_ban_1_visa_han, bao_cao_heybay_theo_doi_tien_do_seeding_heybay_comment_nhac_heybay, bao_cao_heybay_theo_doi_tien_do_seeding_heybay_dashboard_theo_doi, bao_cao_heybay_ma_apps_script_google_sheet_heybay_tab_theo_doi_seeding [INFERRED 0.75]
- **Bốn đòn bẩy KPI tăng 10% doanh thu B2B** — outputs_heybay_kpi_10_ke_hoach_kpi_10_doanh_thu_b2b_don_bay_1_khach_hien_co, outputs_heybay_kpi_10_ke_hoach_kpi_10_doanh_thu_b2b_don_bay_2_xkld_du_hoc, outputs_heybay_kpi_10_ke_hoach_kpi_10_doanh_thu_b2b_don_bay_3_bao_gia_tet, outputs_heybay_kpi_10_ke_hoach_kpi_10_doanh_thu_b2b_don_bay_4_noi_dung [EXTRACTED 1.00]
- **Chuỗi CRM Google Sheet: lead, dedup, chia Sale, dashboard** — bao_cao_heybay_ma_apps_script_google_sheet_heybay_dopost, bao_cao_heybay_ma_apps_script_google_sheet_heybay_chong_trung_toan_cuc, bao_cao_heybay_ma_apps_script_google_sheet_heybay_chia_lead_can_bang, bao_cao_heybay_ma_apps_script_google_sheet_heybay_dashboard_doanh_thu, bao_cao_heybay_ma_apps_script_google_sheet_heybay_crm_4_sale [INFERRED 0.85]
- **Nuôi Fanpage compliance-first documentation set** — marketing_suite_local_nuoi_fanpage_policy, marketing_suite_local_nuoi_fanpage_security, marketing_suite_local_nuoi_fanpage_contributing, marketing_suite_local_nuoi_fanpage_code_of_conduct [INFERRED 0.85]
- **Cơ chế an toàn dàn acc (STOP_ALL, plan/approve, hard caps)** — marketing_suite_local_marketing_suite_acc_manager_readme_stop_all_gate, marketing_suite_local_src_warm_engage_src_readme_two_phase_approval, marketing_suite_local_src_warm_engage_src_readme_hard_caps_safety, marketing_suite_local_nuoi_fanpage_readme_safety_guard [INFERRED 0.75]
- **Generic tool-job flow: launchers -> createTool -> loadTools -> openTool** — marketing_suite_local_src_marketing_suite_src6_static_index_seo_job_launchers, marketing_suite_local_src_marketing_suite_src6_static_index_createtool, marketing_suite_local_src_marketing_suite_src6_static_index_loadtools, marketing_suite_local_src_marketing_suite_src6_static_index_opentool [EXTRACTED 1.00]
- **Unified inbox: ibLoad -> ibRenderFeed -> ibSelect -> ibDoSend over ibCall** — marketing_suite_local_src_marketing_suite_src6_static_index_ibload, marketing_suite_local_src_marketing_suite_src6_static_index_ibrenderfeed, marketing_suite_local_src_marketing_suite_src6_static_index_ibselect, marketing_suite_local_src_marketing_suite_src6_static_index_ibdosend, marketing_suite_local_src_marketing_suite_src6_static_index_ibcall [EXTRACTED 1.00]
- **Seeding pipeline: thư viện spintax -> chiến dịch -> watchers tự tạo chiến dịch -> lịch tự động** — marketing_suite_local_src_marketing_suite_src6_static_index_loadseeds, marketing_suite_local_src_marketing_suite_src6_static_index_loadcampaigns, marketing_suite_local_src_marketing_suite_src6_static_index_seedwatchers, marketing_suite_local_src_marketing_suite_src6_static_index_loadschedules, marketing_suite_local_src_marketing_suite_src6_static_index_spintax [INFERRED 0.85]

## Communities (141 total, 37 thin omitted)

### Community 0 - "Panel Rust: API chính"
Cohesion: 0.03
Nodes (95): ACCOUNT_WINDOW_SECS, ACCOUNT_WINDOW_SHARE_CAP, agent_role_prompt(), AI_POOL_DEFAULT, allowed_ext_origin(), api_bl_list(), api_content_gen(), api_content_playbook_get() (+87 more)

### Community 1 - "Panel Rust: cầu nối Python"
Cohesion: 0.06
Nodes (96): ai_pool_file(), ai_pool_public(), api_bl_add(), api_bl_analytics(), api_bl_articles(), api_bl_check(), api_bl_delete(), api_bl_dir_add() (+88 more)

### Community 2 - "Acc Manager: kho acc & phiên"
Cohesion: 0.07
Nodes (33): main(), Fingerprint, for_seed(), main(), on_term(), find_browser(), launch_args(), launch_command() (+25 more)

### Community 3 - "Script deploy & thư viện chuẩn"
Cohesion: 0.04
Nodes (31): deploy(), get(), process_args(), running_child(), verify_isolated(), farm_call(), verify_new(), wait_for() (+23 more)

### Community 4 - "Crawler worker: lọc & làm giàu lead"
Cohesion: 0.05
Nodes (51): _bing_result_urls(), _ddg_result_urls(), rank(), enrich_batch(), one(), enrich_company(), absorb_own_site(), absorb_verified() (+43 more)

### Community 5 - "Cầu nối Extension (Rust)"
Cohesion: 0.11
Nodes (60): api_ext_bridge_delete(), api_ext_bridge_enqueue(), api_ext_bridge_next(), api_ext_bridge_result(), api_ext_clear_leads(), api_ext_clear_members(), api_ext_custom_ops_delete(), api_ext_custom_ops_list() (+52 more)

### Community 6 - "Panel Rust: job & scheduler"
Cohesion: 0.07
Nodes (62): api_bl_export_csv(), api_campaign_csv(), api_campaign_delete(), api_campaign_log(), api_campaign_set_status(), api_campaign_shot(), api_campaigns(), api_create_tool() (+54 more)

### Community 7 - "HeyBay Autopilot"
Cohesion: 0.10
Nodes (39): acc_crawled_today(), api_req(), compose_natural_seed(), _count_verified_live_comments_in_window(), export_comment_links_csv(), export_master_b2b_csv(), export_saved_posts_files(), _extract_fb_uid() (+31 more)

### Community 8 - "Backlink Manager"
Cohesion: 0.08
Nodes (48): classify_rel(), cmd_add(), cmd_analytics(), cmd_articles_list(), cmd_check(), cmd_delete(), cmd_directory_add(), cmd_directory_delete() (+40 more)

### Community 10 - "Group Finder (Rust)"
Cohesion: 0.07
Nodes (40): arg_val(), collect_groups(), csv_cell(), do_dump_search(), do_search(), eval_bool(), eval_string(), find_subseq() (+32 more)

### Community 11 - "Seed Poster (Rust)"
Cohesion: 0.05
Nodes (42): arg_val(), attach_images_cdp(), eval_bool(), eval_string(), find_subseq(), focus_composer_editor_cdp(), group_url(), ict_hour_min() (+34 more)

### Community 12 - "Warm Engage: tương tác"
Cohesion: 0.06
Nodes (49): arg_val(), build_antidetect_js(), build_comment_probe(), do_run(), find_subseq(), fingerprint_for_profile(), fnv1a_64(), ict_hour_min() (+41 more)

### Community 13 - "Smart Commenter & kịch bản seeding"
Cohesion: 0.09
Nodes (39): ai_evaluate_auto_reply(), ai_suggest_replies(), fallback_suggestions(), sanitize_greenpower_text(), _audit_clean(), delete_script(), export_windows_files(), generate_script() (+31 more)

### Community 14 - "Nuôi Fanpage: app Streamlit"
Cohesion: 0.10
Nodes (21): backups_dir(), create_backup(), list_backups(), restore_backup(), test_page_token(), get_nurture_engine(), export_weekly_html(), get_scheduler() (+13 more)

### Community 15 - "Inbox Hub"
Cohesion: 0.12
Nodes (44): active_fb_bot_ips(), arm_baseline_now(), _arm(), cdp_open_new_tab(), default_hub_data(), extract_kpi_codes(), extract_phones(), fmt_ict() (+36 more)

### Community 16 - "Extension: quét feed"
Cohesion: 0.11
Nodes (43): api(), cookiesFor(), DEFAULT_SETTINGS, ensureMessengerTab(), findMessengerTab(), getLocalDefaults(), getSettings(), missingRequired() (+35 more)

### Community 17 - "Ext Ubuntu Worker (clone)"
Cohesion: 0.16
Nodes (30): assert_cap(), bump_cap(), _cdp_type_comment_with_mentions_and_enter(), _cdp_type_multiline(), exec_bump(), exec_comments(), exec_dm(), exec_feed() (+22 more)

### Community 18 - "Nuôi Fanpage: lõi & cấu hình"
Cohesion: 0.09
Nodes (7): get_browser_manager(), get_activity_logger(), notify(), json_dumps(), run_browser(), random_typing_delay_ms(), with_retries()

### Community 19 - "Acc Manager: CDP & fingerprint"
Cohesion: 0.09
Nodes (17): apply_fingerprint(), page_target(), page_ws_url(), probe(), Cdp, CdpError, http_json(), _recv_exact() (+9 more)

### Community 20 - "Web Crawler (Rust)"
Cohesion: 0.09
Nodes (30): aggregate_leads(), arg_val(), b64_encode(), canonical_domain(), canonical_domain_treats_www_and_bare_equally_and_resolves_relative_links(), clean_brand_from_title(), collect_jsonld(), connect_socks5() (+22 more)

### Community 21 - "Cào công ty B2B"
Cohesion: 0.12
Nodes (27): _clean(), fetch_directory(), _norm_phone(), classify_heysoft_niche(), detect_city(), evaluate_heybay_company(), extract_phones(), fetch_ctymoi_newest() (+19 more)

### Community 22 - "Đồng bộ Google Sheet"
Cohesion: 0.14
Nodes (34): b64url(), build_fb_rows_payload(), build_web_rows_payload(), clean_post_body(), estimate_post_date(), extract_emails(), extract_group_slug(), extract_mst() (+26 more)

### Community 23 - "Extension: scan.js săn khách"
Cohesion: 0.11
Nodes (40): absolutize(), allPhones(), blockImages(), blockText(), bump(), cleanFbUrl(), comments(), commentsGraphql() (+32 more)

### Community 24 - "Nuôi Fanpage: đăng bài FB"
Cohesion: 0.10
Nodes (8): FacebookPoster, _attempt(), re_name(), SessionService, _job(), _job(), _job(), human_delay()

### Community 25 - "FB Crawler Rust: lead HeyBay"
Cohesion: 0.10
Nodes (39): clean_company(), clean_company_and_consultant_at(), Contacts, contains_word(), DOMESTIC_TOUR, EUROPE_ANY, europe_label(), evaluate() (+31 more)

### Community 26 - "Panel Rust: chiến dịch & warm"
Cohesion: 0.10
Nodes (40): account_block_reason(), account_daily_shares_file(), account_share_log_file(), account_shares_in_window(), api_account_blocks_get(), api_create_job(), api_dashboard(), api_login_start() (+32 more)

### Community 27 - "Khôi phục via & test CDP"
Cohesion: 0.11
Nodes (20): handle(), main(), read_exact(), read_frame(), send_frame(), fake_cdp_server(), handle_conn(), main() (+12 more)

### Community 28 - "Apps Script Sheet seeding"
Cohesion: 0.11
Nodes (35): Kịch bản seeding tung hứng nhiều nick, Chuẩn sạch Admin Assist (0 link, 0 SĐT, 0 từ khóa cấm), Kịch bản #1 visa Hàn/Nhật đặt vé và hành lý, Kịch bản #2 du học nghề Đức nối chuyến Doha, Apps Script Google Sheet HeyBay CRM, Các action: distribute_leads, polish_all, clean_rebuild, append_comments, buildPhoneRichText_, buildProfileRichText_ (+27 more)

### Community 29 - "AI Pool router"
Cohesion: 0.12
Nodes (23): acc_effective_status(), acc_ready(), add_or_update_account(), build_metrics(), call_upstream(), delete_account(), _extract_tokens(), H (+15 more)

### Community 30 - "Nuôi Fanpage: nurture & an toàn"
Cohesion: 0.10
Nodes (8): _grade(), HealthEngine, NurtureEngine, SafetyDecision, SafetyGuard, ParallelFanpageTests, fake_publish(), render_nurture()

### Community 31 - "Nuôi Fanpage: publisher & test"
Cohesion: 0.10
Nodes (11): get_facebook_poster(), get_publisher(), Publisher, PublishResult, reset_publisher(), get_account_lock(), reset_scheduler(), stop_all_workers() (+3 more)

### Community 32 - "Crawler worker: API app"
Cohesion: 0.13
Nodes (24): _browser_locked(), company_contact(), company_contact_batch(), company_registry(), CompanyRegistryIn, crawl_directory(), DirectoryIn, EnrichBatchIn (+16 more)

### Community 33 - "Warm Engage: kế hoạch nuôi"
Cohesion: 0.16
Nodes (25): audit_current_group_approval(), browse_feed(), cdp_click(), collect_good_posts_passive(), collect_posts(), do_check_groups(), do_nurture(), do_plan() (+17 more)

### Community 34 - "Fanpage Post Watcher"
Cohesion: 0.13
Nodes (27): account_ready_for_immediate_run(), brand_fallback_spintax(), canonical_post_key(), clean_dead_locks(), clean_post_url(), cmd_delete(), cmd_scan(), cmd_upsert() (+19 more)

### Community 35 - "Crawler: Playwright engine"
Cohesion: 0.14
Nodes (22): main(), parse_netscape(), health(), account_label(), _classify_page(), _dir_present(), fetch_group_members(), fetch_group_posts() (+14 more)

### Community 36 - "Nuôi Fanpage: Suite bridge"
Cohesion: 0.12
Nodes (10): FanpageService, main(), make_handler(), _body(), do_DELETE(), do_GET(), do_POST(), _json() (+2 more)

### Community 37 - "FB Crawler Rust: tuổi bài & relay"
Cohesion: 0.10
Nodes (30): abs_age_parser_cases(), age_parser_cases(), age_parser_english(), b64_encode(), compact_age_tokens_parsed(), days_from_civil(), find_subseq(), group_base() (+22 more)

### Community 38 - "HeyBay push Sheet & hàng chờ bài"
Cohesion: 0.14
Nodes (18): main(), post_ref(), assign_sale_by_market(), get_sheet_totals(), load_cfg(), load_pushed_state(), post_json(), save_cfg() (+10 more)

### Community 39 - "FB Crawler Rust: test lọc bài"
Cohesion: 0.13
Nodes (28): admin_intro_rejected(), append_jsonl(), buyer_with_number_inserted_passes(), buyer_with_typo_wed_passes(), duplicate_post_deduped(), freelancer_reply_rejected(), fresh_seller_ho_anh_duong_rejected(), fresh_seller_nguyen_tuan_rejected() (+20 more)

### Community 40 - "HeyBay Seeding Tracker"
Cohesion: 0.17
Nodes (19): _account_display_name(), _clean_url(), _collect_account_board(), collect_seeding_records(), _add(), _count_master_leads(), _fmt_ts(), _group_slug() (+11 more)

### Community 41 - "Panel Rust: tool job & GSheet"
Cohesion: 0.12
Nodes (27): api_groups_add_to_warm(), api_save_gsheet(), api_test_proxy(), api_tool_sync_sheet(), backlink_py(), company_py(), crawler_bin(), data_dir() (+19 more)

### Community 42 - "FB Crawler Rust: bộ lọc"
Cohesion: 0.12
Nodes (25): apply_filter(), apply_filter_x(), Args, author_block_key(), author_multi_group_gate(), blocklist_uid_rejected(), body_after_header(), buyer_intent_near() (+17 more)

### Community 43 - "SEO Tool: Keyword Lab"
Cohesion: 0.21
Nodes (22): arg_val(), BIG_DOMAINS, bing_unwrap(), decode_entities(), domain_of(), is_homepage(), kd(), out_dir() (+14 more)

### Community 44 - "SEO Tool: audit & gợi ý"
Cohesion: 0.17
Nodes (17): arg_val(), audit_url(), AuditRec, client(), esc(), esc_pub(), IfEmpty, intent_of() (+9 more)

### Community 45 - "WP SEO Auto-fix"
Cohesion: 0.23
Nodes (15): auth_headers(), build_clean_excerpt(), cmd_apply(), cmd_rollback(), cmd_scan(), cmd_test_auth(), detect_seo_plugin(), fix_body_h1() (+7 more)

### Community 46 - "Manifest extension"
Cohesion: 0.10
Nodes (20): action, default_popup, default_title, background, service_worker, type, content_scripts, description (+12 more)

### Community 47 - "Acc Manager: relay & liveness"
Cohesion: 0.15
Nodes (10): start_relay(), handle(), pipe(), serve(), main(), profile_busy(), proxies(), suite_profiles() (+2 more)

### Community 48 - "Extension: popup"
Cohesion: 0.17
Nodes (17): bg(), Cầu nối Marketing Suite (nhận tác vụ, mở Panel 3462), ctx, escapeHtml(), lastHarvestedGroups, pollRecords(), records, refresh() (+9 more)

### Community 49 - "CI Nuôi Fanpage"
Cohesion: 0.10
Nodes (19): jobs, smoke, python-version, name, on, pull_request, push, branches (+11 more)

### Community 50 - "Tài liệu Nuôi Fanpage"
Cohesion: 0.18
Nodes (17): Nuôi Fanpage Changelog (v1-v4), Code of Conduct (Contributor Covenant 2.1), Contributing guide, CI workflow (optional), Bắt đầu trong 10 phút, Page Access Token (Meta Graph API), POLICY - giảm thiểu rủi ro Meta, Nuôi Kênh Facebook Pro README (+9 more)

### Community 52 - "Panel Rust: dedup lead"
Cohesion: 0.18
Nodes (18): api_clear_dedup(), api_rebuild_dedup(), api_save_dedup(), dedup_all_emails(), dedup_all_phones(), dedup_file(), dedup_norm_company_name(), dedup_norm_domain() (+10 more)

### Community 53 - "Panel Rust: profile & proxy"
Cohesion: 0.18
Nodes (19): api_create_profile(), api_delete_profile(), api_proxies(), api_set_proxy(), api_set_proxy_bulk(), base_profiles(), BulkProxyReq, dyn_profiles_file() (+11 more)

### Community 54 - "Audit Sheet: build.mjs"
Cohesion: 0.14
Nodes (12): field(), kpi, ops, plan, savedKpi, savedPlan, setup(), table() (+4 more)

### Community 55 - "Extension: parse bài FB"
Cohesion: 0.25
Nodes (17): cleanUrl(), extractComments(), extractGroups(), extractMembers(), extractMemberSub(), extractPageInfo(), extractPosts(), intentScore() (+9 more)

### Community 56 - "SEO Suite Pro"
Cohesion: 0.23
Nodes (14): build_action_items(), cmd_drift(), cmd_report(), extract_page_signals(), grade_of(), init_drift_db(), main(), norm_url() (+6 more)

### Community 57 - "Kế hoạch KPI +10% B2B"
Cohesion: 0.16
Nodes (18): Kế hoạch tăng 10% doanh thu B2B, Cầu doanh thu: thấp 460 tr, cơ sở 1.050 tr, cao 1.850 tr, Chiến dịch vé Tết cho doanh nghiệp (chốt lịch 04-06/01), Danh sách 57 lead B2B (chỉ giữ tên công ty, xóa SĐT cào), Đối thủ đại lý (Atrip, VietAIR, Vemaybay.vn, Vietnam Booking), Đòn bẩy 1: khách doanh nghiệp hiện có và khách cũ (cơ sở 450 tr), Đòn bẩy 2: XKLĐ, du học và đối tác (cơ sở 300 tr), Đòn bẩy 3: chuyển đổi báo giá và chiến dịch Tết (cơ sở 200 tr) (+10 more)

### Community 58 - "SEO Tool: plugins"
Cohesion: 0.32
Nodes (14): arg_val(), cluster(), deep_audit(), esc(), find_bin(), first_csv_field(), host_of(), linkcheck() (+6 more)

### Community 59 - "SEO đối thủ"
Cohesion: 0.17
Nodes (6): audit_one(), build_gaps(), main(), norm_url(), render_html(), SeoPageParser

### Community 60 - "HeyBay bait harvest"
Cohesion: 0.25
Nodes (9): classify_travel_b2b_comment(), extract_emails(), extract_phones(), extract_websites(), harvest_bait_posts(), load_json(), register_bait_posts_from_campaigns(), save_json() (+1 more)

### Community 62 - "Panel Rust: tạo chiến dịch"
Cohesion: 0.16
Nodes (12): api_create_campaign(), api_create_schedule(), api_create_seed(), CreateCampaignReq, CreateScheduleReq, CreateSeedReq, ict_day_start(), rng_seed() (+4 more)

### Community 63 - "SEO Tool: trust & JSON-LD"
Cohesion: 0.29
Nodes (10): audit_page(), extract_jsonld(), get1(), home_html_text(), ISSUE_INFO, node_types(), norm_url(), PageTrust (+2 more)

### Community 65 - "Caption Studio"
Cohesion: 0.28
Nodes (7): ai_rewrite_caption(), _has_cta(), local_improve_caption(), _starts_with_hook(), suggest_ctas(), suggest_hooks(), render_studio()

### Community 66 - "Nuôi Fanpage: Playwright worker"
Cohesion: 0.18
Nodes (3): get_worker(), PlaywrightWorker, job()

### Community 67 - "Extension: tùy chọn"
Cohesion: 0.23
Nodes (11): Auto-Scan săn khách định kỳ, bg(), Hạn mức an toàn trong ngày, init(), Kết nối Panel qua token (header x-panel-token, 127.0.0.1:3462), renderCaps(), Cookie phiên bắt buộc FB/TikTok/Zalo, setStatus() (+3 more)

### Community 68 - "Tài liệu Acc Manager & Warm"
Cohesion: 0.21
Nodes (10): Hướng dẫn chạy Marketing Suite Local trên Windows, Cấu trúc gói (marketing-suite, ai-pool, fb-crawler, fb-uploads, src), Acc Manager PC README, Kỷ luật vận hành dàn acc (1 acc 1 proxy, nuôi 2 tuần, rollout 3 đợt), Cổng an toàn STOP_ALL khi acc checkpoint, Kiến trúc 3 lớp: kho acc, dấu vân tay, launcher, warm-engage README, Trần cứng, dừng khi checkpoint, giờ chạy 08:00-21:30 (+2 more)

### Community 69 - "Panel Rust: đăng nhập từ xa"
Cohesion: 0.21
Nodes (9): api_login_key(), api_login_type(), clear_focused_field(), enable_post_actions(), LoginKeyReq, LoginSession, LoginTypeReq, tap_key() (+1 more)

### Community 70 - "Kế hoạch SEO/GEO HeyBay"
Cohesion: 0.26
Nodes (12): Sửa nút báo giá trang B2B và gắn link từ trang chủ, SEO và GEO cho HeyBay, Bài Tết 2027: gộp ba URL trùng chủ đề, Bản đồ từ khóa và URL, Đo lường 30 ngày và bộ câu hỏi GEO, GEO: AI Overviews, ChatGPT Search, Perplexity dẫn nguồn, Mẫu JSON-LD Organization, Kiểm tra website: pháp nhân không đồng nhất, FAQ đổi vé, bài Tết trùng (+4 more)

### Community 71 - "Pilot seeding 4 tuần"
Cohesion: 0.22
Nodes (11): Kế hoạch pilot seeding HeyBay, Chỉ số chi phí trên booking, Công thức tăng trưởng booking: pilot 28 ngày so 28 ngày trước, chỉ tiêu mốc x1,10, Kênh Fanpage HeyBay, Kênh nhóm Facebook (5-8 nhóm, 2-3 bài hữu ích), Kênh Facebook Reels và TikTok, Mã nguồn HB-NHOM / HB-PAGE / HB-VIDEO, Mục tiêu tăng ít nhất 10% booking B2C đã chốt (+3 more)

### Community 72 - "SEO Tool: interlink"
Cohesion: 0.33
Nodes (9): Article, cosine(), find_context(), keyword_from_title(), ngrams(), norm_url(), run(), tfidf_vectors() (+1 more)

### Community 73 - "Extension: net-hook GraphQL"
Cohesion: 0.29
Nodes (6): callGraphQL(), pageTokens(), parseGraphQLBody(), pushRecord(), rememberOp(), serializeBodyPreview()

### Community 74 - "Share engine (pilot)"
Cohesion: 0.24
Nodes (3): main(), _find_clickable(), validate_share_inputs()

### Community 75 - "Crawler: facebook-scraper engine"
Cohesion: 0.29
Nodes (5): EngineUnavailable, fetch_group_posts(), fetch_group_search(), _load_get_posts(), _normalise_post()

### Community 76 - "FB Crawler Rust: xuất lead CSV"
Cohesion: 0.29
Nodes (10): csv_escape(), enrich_lead_metadata(), extract_numeric_uid(), LeadRec, member_dedup_key(), member_uid_priority_and_exports(), MemberLink, now_unix() (+2 more)

### Community 77 - "Panel UI: tab Seeding"
Cohesion: 0.20
Nodes (10): Extension bridge enqueue (api/ext/bridge/enqueue: scan/dm tasks on Ubuntu acc or Extension), Tải bảng KPI HeyBay (api/heybay/plan xlsx), openLeadDmBridge(), loadFanpagePostsInto()/wireFanpagePicker() (api/ext/fanpage-posts, Post ID sạch không tracking), loadSeeds() (api/seeds), openExtDmDialog() (Messenger DM dual-verify), renderHeyBayDrafts() (mẫu [T12/2026] [HB-...]), renderLeads() (Lead Inbox lọc hạng S/A/B, SĐT) (+2 more)

### Community 78 - "SEO Tool: content audit"
Cohesion: 0.27
Nodes (8): audit_content(), ContentAudit, DEFINITION_PATTERNS, FILLER_EN, FILLER_VI, run(), strip_html(), UNITS

### Community 79 - "SEO Tool: schema JSON-LD"
Cohesion: 0.33
Nodes (8): AI_BOTS, article_jsonld(), breadcrumb_jsonld(), check_ai_bots(), direct_answer_html(), esc_html(), get(), run()

### Community 81 - "Plan seeding 30 ngày & chi phí"
Cohesion: 0.28
Nodes (9): Kế hoạch triển khai seeding toàn diện 30 ngày, Ba đầu việc xin chị chốt, Dự toán 2 phương án (0-100k và 300-500k/tháng), Lộ trình 4 tuần (1 acc đến 3 acc song song, 12 nhóm đến 25-30 nhóm), Proxy IP riêng mỗi tài khoản, via cổ, Kế hoạch seeding 30 ngày đầu HeyBay, Tracking 3 lớp (hệ thống, traffic UTM, chuyển đổi mã Sale), Chi phí tool đã có trong dự toán (425-615k tháng đầu, 225-375k sau) (+1 more)

### Community 82 - "Điều chỉnh plan seeding"
Cohesion: 0.25
Nodes (8): Auto seeding qua Graph API Fanpage + spintax + First Comment, Bốn hình thức seeding (nhóm FB, bình luận, đánh giá thật, TikTok/video), Cào thành viên nhóm Du học/XKLĐ lấy lead B2B (35 lead, 17 SĐT), Năm style video HeyBay đã duyệt, Trần an toàn cứng 3 bài/ngày/acc, giãn cách 3-6 phút, Chính sách Meta về hành vi không xác thực, Điều chỉnh plan seeding: dừng nuôi nick, dừng cào SĐT, Tắt watcher watch-heybay trước bài đầu tiên

### Community 83 - "SEO Tool: striking distance"
Cohesion: 0.42
Nodes (7): GscRow, opportunity(), page_status(), parse_csv(), parse_ctr(), parse_num(), run()

### Community 84 - "Extension: post-actions"
Cohesion: 0.31
Nodes (4): close(), interact(), nativeControls(), startPicking()

### Community 86 - "Panel Rust: bộ nhóm"
Cohesion: 0.39
Nodes (9): api_create_group_set(), api_delete_group_set(), api_group_sets(), CreateGroupSetReq, default_group_sets(), group_sets_file(), GroupSet, load_group_sets() (+1 more)

### Community 87 - "Panel: post-actions.js"
Cohesion: 0.31
Nodes (4): close(), interact(), nativeControls(), startPicking()

### Community 88 - "Báo cáo chi phí KPI 10%"
Cohesion: 0.33
Nodes (9): Định nghĩa doanh thu và kỳ gốc cần kế toán xác nhận, Báo cáo chi phí đạt KPI tăng 10%, Chi trực tiếp mỗi cơ hội (75k, 100k, 150k) so với trần 6,25 triệu, Kế hoạch đo 28 ngày, Kịch bản số doanh nghiệp có đơn và số cơ hội, KPI cấp công ty: kỳ gốc 10/11/12 tỷ tới mục tiêu 11/12,1/13,2 tỷ, Phần còn thiếu cần bù = mục tiêu - dự báo doanh thu, Trần chi dựa trên tỷ lệ đóng góp (3%, 5%, 8%) (+1 more)

### Community 89 - "Tương tác bài đăng: content"
Cohesion: 0.31
Nodes (4): close(), interact(), nativeControls(), startPicking()

### Community 90 - "Tương tác bài đăng: manifest"
Cohesion: 0.22
Nodes (8): action, default_popup, default_title, description, manifest_version, name, permissions, version

### Community 91 - "Chiến dịch tương tác B2B T12"
Cohesion: 0.25
Nodes (8): UTM campaign heybay_seeding_pilot, Chiến dịch bài tương tác B2B T12, Bản nháp trong hàng chờ Nuôi Fanpage (trạng thái draft), Đo lường (bình luận đúng đối tượng, inbox đủ thông tin, GA4, mã HB-TT-xx), Chiến dịch bài tương tác B2B Fanpage HB-TT-T12, Lịch đăng 7 bài (#13-#19) 08/12-29/12, Quy tắc trả lời bình luận (trong 2 giờ, inbox, ẩn spam), UTM heybay_tuongtac_b2b_t12

### Community 92 - "FB Crawler Rust: vào nhóm & feed"
Cohesion: 0.43
Nodes (6): eval_json_str(), feed_signature(), join_group(), page_flag(), wait_feed_growth(), wait_feed_ready()

### Community 93 - "Panel UI: cào FB & tự động hóa"
Cohesion: 0.36
Nodes (8): EXT_STATE shared state (leads, members, bridge tasks, sessions, custom ops), extLoad() (api/ext/state), Group presets / Bộ nhóm (api/group-sets), Dedup engine UI: loadDedup() (api/dedup, 4 lớp chống trùng), loadProfiles() (api/profiles), PROFILES shared state (acc list reused by FB scrape, seeding, warm, proxy, schedules), Tab Tự động hóa & Sheet (Google Sheet, chống trùng, lịch 24/7), Tab Cào Facebook (tạo lượt, lịch sử, Lead Inbox, Săn khách nhanh & DM)

### Community 94 - "Panel UI: Inbox"
Cohesion: 0.32
Nodes (8): Inbox auto-reply/auto-hide/auto-scan settings (api/inbox/settings), ibCall() (api/inbox/*), ibDoSend() (reply / private reply), ibLoad() (api/inbox/state), ibRenderFeed(), ibSelect(), ibState shared state (inbox items, counts, clones, fanpages, settings), Tab Chat & bình luận (hộp thư hợp nhất Clone + Fanpage)

### Community 95 - "Setup nháp HeyBay tháng 12"
Cohesion: 0.46
Nodes (6): draft_title(), heybay_drafts(), main(), request(), prepare(), status()

### Community 96 - "Patch note membersfix"
Cohesion: 0.33
Nodes (7): Patch note membersfix 2026-11-23 (playwright_engine.py), _EXTRACT_MEMBERS_JS extractor thành viên nhóm, all-in-scraper members_parse.py, Denylist nhãn giao diện (UI_LABELS / is_ui_label), fb-crawler worker requirements, facebook-scraper 0.2.59 (engine chính, cũ), playwright 1.49.1 (fallback / member-list engine)

### Community 97 - "FB Crawler Rust: khóa bài & ứng viên"
Cohesion: 0.33
Nodes (7): build_heybay_candidates(), canonical_profile_url(), post_key(), PostRec, seen_key(), seen_key_uses_post_id(), username_from_url()

### Community 98 - "Panel UI: Fanpage & Pool"
Cohesion: 0.38
Nodes (7): AI Pool actions: aiResetAcc/aiToggleAcc/aiDeleteAcc/add/healthcheck (api/pool/ai/*), Phòng Marketing Agent 13 vai trò & UGC K3 (api/content/gen, drafts, playbook), fpLoad() (api/fanpage/state), fpSubmitPost() (api/fanpage/posts), poolLoad() (api/pool/fb, api/pool/ai/metrics), Tab Nuôi Fanpage (Graph API, SafetyGuard, đăng song song), Tab Pool tài khoản (Pool FB, AI Pool Muse Router, Phòng Marketing Agent)

### Community 99 - "Panel UI: SEO & web"
Cohesion: 0.33
Nodes (6): Backlink publisher & live monitor (api/backlinks/*), Live Chrome toggle (api/ui-prefs), Marketing Suite single-page panel UI (index.html), SEO/Web job launcher buttons (company, web, suggest, audit, GEO, report, drift, compare...), Tab SEO & audit (từ khóa, audit, plugin, GEO, báo cáo, WP Auto-Fix, backlink), Tab Cào công ty & web (ngách, số năm tuổi, URL)

### Community 100 - "Panel UI: Dàn acc & Tìm group"
Cohesion: 0.29
Nodes (6): farmApi()/farmLoad() (api/farm/*), Dialog Tương tác bài đăng (api/login/start mode post_actions), gfLoadState()/Tìm nhóm (api/groups/find, state, add-to-warm), Remote login viewer: openLogin/mountLoginViewer/refreshLogin (api/login/*), Tab Dàn acc (Acc Manager: profile, proxy, dấu vân tay, cầu dao), Tab Tìm group (tìm nhóm Facebook theo từ khóa)

### Community 101 - "Panel UI: Nuôi acc & chiến dịch"
Cohesion: 0.33
Nodes (7): loadCampaigns()/openCamp()/campRun() (api/campaigns), loadSchedules()/schedule creator (api/schedules, 24/7), Smart-comment guides: scGuideLoad() & test (api/smart-comment/*), Seed watchers: loadSeedWatchers()/scanSeedWatchers() (api/seeding/watchers), Spintax variant counter countSpintax() (>=27 biến thể cho >=4 nhóm), Tab Nuôi acc (like/comment theo kế hoạch, AI đọc bài kéo khách B2B), wmLoad() & warm plan/run/stop (api/warm/*)

### Community 102 - "Panel Rust: chặn tài khoản"
Cohesion: 0.47
Nodes (6): account_blocks_file(), api_account_blocks_clear(), clear_account_block(), ClearBlockReq, load_account_blocks(), mark_account_blocked()

### Community 103 - "Panel UI: tool jobs"
Cohesion: 0.47
Nodes (6): auditProspectSeo() (báo cáo SEO cho prospect), createTool() (POST api/tools generic job launcher), FILES map (output files per tool kind), loadTools() (api/tools), openTool() (api/tools/{id}, shared Web/SEO job detail), renderWebLeads() (danh bạ doanh nghiệp)

### Community 104 - "Panel UI: điều hướng & jobs"
Cohesion: 0.33
Nodes (5): goTab(), loadGSheet()/saveGSheet() (api/gsheet), loadJobs() (api/jobs), loadWpPlan()/WP Auto-Fix apply & rollback (api/wp/*), openJob() (api/jobs/{id})

### Community 105 - "Panel UI: tổng quan & proxy"
Cohesion: 0.40
Nodes (6): loadDashboard() (api/dashboard), loadSystem() (api/system), Proxy management (api/proxies, proxies/test, proxies/bulk), refreshOverview(), Tab Tài khoản & proxy (phiên đăng nhập từ xa, proxy), Tab Tổng quan (dashboard, health, quick actions)

### Community 106 - "Spec Marketing Suite"
Cohesion: 0.33
Nodes (6): Spec cải thiện Marketing Suite, Dàn acc: Sửa proxy, proxy riêng mỗi acc, HeyBay seeding pilot (tăng 10% booking, tháng 12/2026), HEYSOFT chiến dịch tin nhắn (ngân sách 200.000 đ), Nhu cầu MS-01..MS-05 (launcher, trạng thái tải, cửa sổ hẹp, lưu dữ liệu, song song Fanpage), Mã nguồn seeding HB-NHOM/HB-PAGE + UTM

### Community 108 - "Script vào nhóm FB"
Cohesion: 0.60
Nodes (3): find_button(), join_one(), page_text()

### Community 109 - "Tương tác bài đăng: popup"
Cohesion: 0.40
Nodes (3): start, status, Tương tác bài đăng Facebook (Chrome extension README)

### Community 112 - "Regression script"
Cohesion: 0.83
Nodes (3): bad(), ok(), regression.sh script

## Knowledge Gaps
- **68 isolated node(s):** `DISPLAY`, `DISPLAY`, `nuoi-kenh-facebook-pro`, `fb-group-crawler`, `group-finder` (+63 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 643 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **37 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Database` connect `Nuôi Fanpage: database` to `Nuôi Fanpage: lõi & cấu hình`, `Nuôi Fanpage: app Streamlit`, `Nuôi Fanpage: publisher & test`?**
  _High betweenness centrality (0.029) - this node is a cross-community bridge._
- **What connects `DISPLAY`, `DISPLAY`, `nuoi-kenh-facebook-pro` to the rest of the system?**
  _68 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Panel Rust: API chính` be split into smaller, more focused modules?**
  _Cohesion score 0.027409372236958444 - nodes in this community are weakly interconnected._
- **Why does `now_s()` connect `Panel Rust: chiến dịch & warm` to `Panel Rust: API chính`, `Panel Rust: cầu nối Python`, `Cầu nối Extension (Rust)`, `Panel Rust: job & scheduler`, `Panel Rust: dedup lead`, `Panel Rust: bộ nhóm`, `Panel Rust: tạo chiến dịch`?**
  _High betweenness centrality (0.018) - this node is a cross-community bridge._
- **Should `Panel Rust: cầu nối Python` be split into smaller, more focused modules?**
  _Cohesion score 0.05813234384662956 - nodes in this community are weakly interconnected._
- **Why does `FanpageService` connect `Nuôi Fanpage: Suite bridge` to `Graph API client`, `Nuôi Fanpage: nurture & an toàn`, `Nuôi Fanpage: publisher & test`?**
  _High betweenness centrality (0.016) - this node is a cross-community bridge._
- **Should `Acc Manager: kho acc & phiên` be split into smaller, more focused modules?**
  _Cohesion score 0.07359781121751026 - nodes in this community are weakly interconnected._