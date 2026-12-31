#include "pch.h"
#include "BatchExecutor.h"
#include "BatchExecutor.g.cpp"

#include <winrt/NativeScript.Mason.h>
#include <winrt/Windows.Storage.Streams.h>
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <limits>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

#include "Aria.h"
#include "BufferUtil.h"
#include "ChildContent.h"
#include "Css.h"
#include "CssSteps.h"
#include "Event.h"
#include "Events.h"
#include "Focus.h"
#include "Hover.h"
#include "Input.h"
#include "Invalidation.h"
#include "Node.h"
#include "PanelCore.h"
#include "ScrollHost.h"
#include "StyleKeys.h"
#include "Text.h"
#include "TextArea.h"
#include "VisualApply.h"

using namespace winrt;

namespace
{
    namespace nsm = winrt::NativeScript::Mason;
    namespace mux = winrt::xaml;
    namespace muxc = winrt::xaml::Controls;
    namespace native = winrt::NativeScript::Mason::implementation;

    enum Opcode : uint8_t
    {
        kOpCreateNode = 0x01,
        kOpDestroyNode = 0x02,
        kOpInsertChild = 0x03,
        kOpRemoveChild = 0x04,
        kOpWriteStyleBytes = 0x05,
        kOpCommitStyle = 0x06,
        kOpApplyCssDecls = 0x07,
        kOpSetText = 0x08,
        kOpSetImageSrc = 0x09,
        kOpSetScrollOptions = 0x0A,
        kOpSetInputProp = 0x0B,
        kOpSetEventMask = 0x0C,
        kOpLayoutRoot = 0x0D,
        kOpSetPseudoState = 0x0E,
        kOpSetAria = 0x0F,
    };

    enum NodeKind : uint8_t
    {
        kKindView = 0,
        kKindText = 1,
        kKindTextNode = 2,
        kKindImage = 3,
        kKindScroll = 4,
        kKindButton = 5,
        kKindInput = 6,
        kKindTextArea = 7,
        kKindList = 8,
        kKindLi = 9,
        kKindBr = 10,
        kKindForeign = 11,
    };

    enum EventMaskBits : uint32_t
    {
        kEvtClick = 1u << 0,
        kEvtPointer = 1u << 1,
        kEvtHover = 1u << 2,
        kEvtInput = 1u << 3,
        kEvtFocus = 1u << 4,
        kEvtScroll = 1u << 5,
        kEvtLayout = 1u << 6,
        kEvtKey = 1u << 7,
    };

    template <typename T>
    T ReadLE(const uint8_t* ptr) noexcept
    {
        T v{};
        std::memcpy(&v, ptr, sizeof(T));
        return v;
    }

    bool SliceValid(uint32_t offset, uint32_t len, uint32_t total) noexcept
    {
        return offset <= total && len <= total - offset;
    }

    winrt::hstring Utf8ToHstring(const uint8_t* data, uint32_t len)
    {
        if (!data || len == 0) return {};
        const char* src = reinterpret_cast<const char*>(data);
        // Fast stack path for short strings (e.g. recycled virtual list labels).
        wchar_t stack[256];
        if (len < 256)
        {
            const int n = MultiByteToWideChar(CP_UTF8, 0, src, static_cast<int>(len), stack, 256);
            if (n > 0) return winrt::hstring(stack, static_cast<uint32_t>(n));
        }
        const int needed = MultiByteToWideChar(CP_UTF8, 0, src, static_cast<int>(len), nullptr, 0);
        if (needed <= 0) return {};
        std::wstring wide(static_cast<size_t>(needed), L'\0');
        MultiByteToWideChar(CP_UTF8, 0, src, static_cast<int>(len), wide.data(), needed);
        return winrt::hstring(wide);
    }

    void AppendJsonEscaped(std::string& out, std::string_view s)
    {
        out.push_back('"');
        for (unsigned char c : s)
        {
            switch (c)
            {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\b': out += "\\b"; break;
            case '\f': out += "\\f"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20)
                {
                    char buf[8];
                    std::snprintf(buf, sizeof(buf), "\\u%04x", static_cast<unsigned int>(c));
                    out += buf;
                }
                else
                {
                    out.push_back(static_cast<char>(c));
                }
                break;
            }
        }
        out.push_back('"');
    }

    void AppendJsonDouble(std::string& out, double v)
    {
        if (!std::isfinite(v))
        {
            out += "0";
            return;
        }
        char buf[48];
        std::snprintf(buf, sizeof(buf), "%.6g", v);
        out += buf;
    }

    std::string SerializeEventJson(mux::UIElement const& target, nsm::Event const& e)
    {
        const std::string type = winrt::to_string(e.Type());
        std::string json;
        json.reserve(160);
        json += "{\"type\":";
        AppendJsonEscaped(json, type);
        json += ",\"timeStamp\":";
        AppendJsonDouble(json, e.TimeStamp());

        if (type.starts_with("pointer"))
        {
            json += ",\"pointerId\":" + std::to_string(e.PointerId());
            json += ",\"pointerType\":";
            AppendJsonEscaped(json, winrt::to_string(e.PointerType()));
            json += ",\"isPrimary\":";
            json += e.IsPrimary() ? "true" : "false";
            json += ",\"clientX\":"; AppendJsonDouble(json, e.ClientX());
            json += ",\"clientY\":"; AppendJsonDouble(json, e.ClientY());
            json += ",\"offsetX\":"; AppendJsonDouble(json, e.OffsetX());
            json += ",\"offsetY\":"; AppendJsonDouble(json, e.OffsetY());
            json += ",\"button\":" + std::to_string(e.Button());
            json += ",\"buttons\":" + std::to_string(e.Buttons());
            json += ",\"pressure\":"; AppendJsonDouble(json, e.Pressure());
        }
        else if (type == "input" || type == "change")
        {
            if (auto inp = target ? target.try_as<nsm::Input>() : nullptr)
            {
                json += ",\"value\":";
                AppendJsonEscaped(json, winrt::to_string(inp.Value()));
                json += ",\"checked\":";
                json += inp.Checked() ? "true" : "false";
            }
            else if (auto ta = target ? target.try_as<nsm::TextArea>() : nullptr)
            {
                json += ",\"value\":";
                AppendJsonEscaped(json, winrt::to_string(ta.Value()));
            }
            const auto data = e.Data();
            if (!data.empty())
            {
                json += ",\"data\":";
                AppendJsonEscaped(json, winrt::to_string(data));
            }
            const auto inputType = e.InputType();
            if (!inputType.empty())
            {
                json += ",\"inputType\":";
                AppendJsonEscaped(json, winrt::to_string(inputType));
            }
        }
        else if (type == "scroll" || type == "scrollend")
        {
            const double sx = target ? mason_scroll::Offset(target, false) : 0.0;
            const double sy = target ? mason_scroll::Offset(target, true) : 0.0;
            json += ",\"scrollLeft\":"; AppendJsonDouble(json, sx);
            json += ",\"scrollTop\":"; AppendJsonDouble(json, sy);
        }
        else if (type == "keydown" || type == "keyup")
        {
            json += ",\"key\":"; AppendJsonEscaped(json, winrt::to_string(e.Key()));
            json += ",\"code\":"; AppendJsonEscaped(json, winrt::to_string(e.Code()));
            json += ",\"repeat\":"; json += e.Repeat() ? "true" : "false";
            json += ",\"ctrlKey\":"; json += e.CtrlKey() ? "true" : "false";
            json += ",\"shiftKey\":"; json += e.ShiftKey() ? "true" : "false";
            json += ",\"altKey\":"; json += e.AltKey() ? "true" : "false";
            json += ",\"metaKey\":"; json += e.MetaKey() ? "true" : "false";
        }
        json.push_back('}');
        return json;
    }

    enum AriaProp : uint16_t
    {
        kAriaLabel = 1,
        kAriaRole = 2,
        kAriaChecked = 3,
        kAriaDisabled = 4,
        kAriaExpanded = 5,
        kAriaHidden = 6,
        kAriaSelected = 7,
        kAriaLive = 8,
        kAriaValueMin = 9,
        kAriaValueMax = 10,
        kAriaValueNow = 11,
        kAriaValueText = 12,
    };

    winrt::hstring AriaAttrName(uint16_t propId)
    {
        switch (propId)
        {
        case kAriaLabel: return L"aria-label";
        case kAriaRole: return L"role";
        case kAriaChecked: return L"aria-checked";
        case kAriaDisabled: return L"aria-disabled";
        case kAriaExpanded: return L"aria-expanded";
        case kAriaHidden: return L"aria-hidden";
        case kAriaSelected: return L"aria-selected";
        case kAriaLive: return L"aria-live";
        case kAriaValueMin: return L"aria-valuemin";
        case kAriaValueMax: return L"aria-valuemax";
        case kAriaValueNow: return L"aria-valuenow";
        case kAriaValueText: return L"aria-valuetext";
        case 13: return L"aria-labelledby";
        case 14: return L"aria-describedby";
        case 15: return L"aria-pressed";
        case 16: return L"aria-level";
        case 17: return L"aria-posinset";
        case 18: return L"aria-setsize";
        case 19: return L"aria-modal";
        case 20: return L"aria-readonly";
        case 21: return L"aria-required";
        case 22: return L"aria-invalid";
        case 23: return L"aria-busy";
        case 24: return L"aria-orientation";
        case 25: return L"aria-current";
        case 26: return L"aria-haspopup";
        case 27: return L"aria-controls";
        default: return {};
        }
    }

    void ApplyRestCss(
        mux::UIElement const& element,
        ::CMason* masonPtr,
        ::CMasonNode* nodePtr,
        uint8_t* styleData,
        uint64_t (&state)[2],
        std::string_view rest,
        uint32_t currentColor,
        float em,
        float rem)
    {
        bool hasGrid = false;
        std::string gAutoRows, gAutoCols, gCol, gColStart, gColEnd, gRow, gRowStart, gRowEnd, gTplRows, gTplCols, gArea, gTplAreas;
        bool hasAutoRows = false, hasAutoCols = false, hasCol = false, hasColStart = false, hasColEnd = false;
        bool hasRow = false, hasRowStart = false, hasRowEnd = false, hasTplRows = false, hasTplCols = false, hasArea = false, hasTplAreas = false;

        size_t pos = 0;
        while (pos < rest.size())
        {
            size_t rs = rest.find('\x1e', pos);
            if (rs == std::string_view::npos) rs = rest.size();
            const std::string_view entry = rest.substr(pos, rs - pos);
            pos = rs + 1;
            const size_t us = entry.find('\x1f');
            if (us == std::string_view::npos) continue;
            const std::string_view name = entry.substr(0, us);
            const std::string_view value = entry.substr(us + 1);
            const winrt::hstring hval = Utf8ToHstring(
                reinterpret_cast<const uint8_t*>(value.data()),
                static_cast<uint32_t>(value.size()));

            if (name == "opacity")
            {
                char* end = nullptr;
                std::string tmp(value);
                const double v = std::strtod(tmp.c_str(), &end);
                if (end != tmp.c_str() && std::isfinite(v)) native::Css::ApplyOpacity(element, std::clamp(v, 0.0, 1.0));
            }
            else if (name == "font-family")
            {
                mason_content::SetFont(element, hval);
                if (auto inp = element.try_as<nsm::Input>()) inp.SetFontFamily(hval);
                else if (auto ta = element.try_as<nsm::TextArea>()) ta.SetFontFamily(hval);
            }
            else if (name == "text-shadow")
            {
                if (auto txt = element.try_as<nsm::Text>()) txt.SetTextShadow(hval, currentColor, em, rem);
                else if (auto inp = element.try_as<nsm::Input>()) inp.SetTextShadow(hval, currentColor, em, rem);
            }
            else if (name == "font-feature-settings")
            {
                if (auto txt = element.try_as<nsm::Text>()) txt.SetFontFeatureSettings(hval);
            }
            else if (name == "box-shadow")
            {
                native::Css::SetBoxShadow(element, hval, currentColor, em, rem);
            }
            else if (name == "transform")
            {
                double w = 0.0, h = 0.0;
                if (auto fe = element.try_as<mux::FrameworkElement>())
                {
                    w = fe.ActualWidth();
                    h = fe.ActualHeight();
                }
                native::Css::SetTransform(element, hval, w, h, em, rem);
            }
            else if (name == "cursor")
            {
                mason_hover::SetCursor(element, hval);
            }
            else if (name == "pointer-events")
            {
                mason_events::SetPointerEvents(element, value == "none" ? 1 : 0);
            }
            else if (name == "filter")
            {
                native::Css::SetFilter(element, hval, currentColor, em, rem);
            }
            else if (name == "backdrop-filter")
            {
                native::Css::SetBackdropFilter(element, hval, currentColor, em, rem);
            }
            else if (name == "background" || name == "background-image")
            {
                const double bgRes = native::Css::SetBackground(element, name == "background" ? 0 : 1, hval);
                if (bgRes >= 4294967296.0 && styleData)
                {
                    const uint32_t argb = (bgRes >= 8589934592.0)
                        ? currentColor
                        : static_cast<uint32_t>(bgRes - 4294967296.0);
                    std::memcpy(styleData + mason_style_keys::kBackgroundColor, &argb, sizeof(argb));
                    styleData[mason_style_keys::kBackgroundColorState] = 1;
                    styleData[mason_style_keys::kBackgroundColorType] = 0;
                    state[0] |= (1ull << mason_state_keys::kBackgroundColor);
                }
            }
            else if (name == "border-image")
            {
                native::Css::SetBorderImage(element, hval);
            }
            else if (name == "grid-auto-rows") { gAutoRows = std::string(value); hasAutoRows = hasGrid = true; }
            else if (name == "grid-auto-columns") { gAutoCols = std::string(value); hasAutoCols = hasGrid = true; }
            else if (name == "grid-column") { gCol = std::string(value); hasCol = hasGrid = true; }
            else if (name == "grid-column-start") { gColStart = std::string(value); hasColStart = hasGrid = true; }
            else if (name == "grid-column-end") { gColEnd = std::string(value); hasColEnd = hasGrid = true; }
            else if (name == "grid-row") { gRow = std::string(value); hasRow = hasGrid = true; }
            else if (name == "grid-row-start") { gRowStart = std::string(value); hasRowStart = hasGrid = true; }
            else if (name == "grid-row-end") { gRowEnd = std::string(value); hasRowEnd = hasGrid = true; }
            else if (name == "grid-template-rows") { gTplRows = std::string(value); hasTplRows = hasGrid = true; }
            else if (name == "grid-template-columns") { gTplCols = std::string(value); hasTplCols = hasGrid = true; }
            else if (name == "grid-area") { gArea = std::string(value); hasArea = hasGrid = true; }
            else if (name == "grid-template-areas") { gTplAreas = std::string(value); hasTplAreas = hasGrid = true; }
        }

        if (hasGrid && masonPtr && nodePtr)
        {
            mason_style_update_non_buffer_data(
                masonPtr,
                nodePtr,
                hasAutoRows ? gAutoRows.c_str() : nullptr,
                hasAutoCols ? gAutoCols.c_str() : nullptr,
                hasCol ? gCol.c_str() : nullptr,
                hasColStart ? gColStart.c_str() : nullptr,
                hasColEnd ? gColEnd.c_str() : nullptr,
                hasRow ? gRow.c_str() : nullptr,
                hasRowStart ? gRowStart.c_str() : nullptr,
                hasRowEnd ? gRowEnd.c_str() : nullptr,
                hasTplRows ? gTplRows.c_str() : nullptr,
                hasTplCols ? gTplCols.c_str() : nullptr,
                hasArea ? gArea.c_str() : nullptr,
                hasTplAreas ? gTplAreas.c_str() : nullptr);
            state[0] |= (1ull << mason_state_keys::kDisplay);
        }
    }
}

namespace mason_batch
{
    struct NodeEntry
    {
        uint32_t id{ 0 };
        uint8_t kind{ 0 };
        uint8_t subkind{ 0 };
        uint16_t flags{ 0 };
        mux::UIElement outerUI{ nullptr };
        mux::UIElement contentUI{ nullptr };
        nsm::IMasonElement masonElement{ nullptr };
        nsm::Node node{ nullptr };
        muxc::ScrollViewer scrollViewer{ nullptr };
        mux::UIElement foreignChild{ nullptr };
        uint32_t parentId{ 0 };
        uint32_t eventMask{ 0 };
        std::vector<std::pair<winrt::hstring, int64_t>> listeners;
        winrt::event_token sizeChangedToken{};
        bool sizeChangedHooked{ false };
    };

    struct State : std::enable_shared_from_this<State>
    {
        std::unordered_map<uint32_t, NodeEntry> nodes;
        EventCallback eventCallback{ nullptr };
        void* eventUserCtx{ nullptr };

        ~State()
        {
            ClearAll();
        }

        void ClearAll()
        {
            std::vector<uint32_t> ids;
            ids.reserve(nodes.size());
            for (auto const& kv : nodes) ids.push_back(kv.first);
            for (uint32_t id : ids) DestroyNode(id);
            nodes.clear();
        }

        void EmitEvent(uint32_t nodeId, const char* eventType, const char* payloadJson) const noexcept
        {
            if (!eventCallback || !eventType) return;
            try
            {
                eventCallback(eventUserCtx, nodeId, eventType, payloadJson ? payloadJson : "{}");
            }
            catch (...)
            {
            }
        }

        void UnhookEvents(NodeEntry& entry)
        {
            if (entry.contentUI)
            {
                for (auto const& [type, listenerId] : entry.listeners)
                {
                    mason_events::Remove(entry.contentUI, type, listenerId);
                }
            }
            entry.listeners.clear();
            if (entry.sizeChangedHooked)
            {
                if (auto fe = entry.outerUI ? entry.outerUI.try_as<mux::FrameworkElement>() : nullptr)
                {
                    fe.SizeChanged(entry.sizeChangedToken);
                }
                entry.sizeChangedHooked = false;
            }
            entry.eventMask = 0;
        }

        void AddMasonEvent(NodeEntry& entry, winrt::hstring const& type)
        {
            if (!entry.contentUI) return;
            const uint32_t nodeId = entry.id;
            std::weak_ptr<State> weakState = weak_from_this();
            auto weakTarget = winrt::make_weak(entry.contentUI);
            nsm::EventListener listener = [weakState, weakTarget, nodeId](nsm::Event const& e)
            {
                auto state = weakState.lock();
                if (!state || !state->eventCallback || !e) return;
                auto target = weakTarget.get();
                const std::string typeUtf8 = winrt::to_string(e.Type());
                const std::string json = SerializeEventJson(target, e);
                state->EmitEvent(nodeId, typeUtf8.c_str(), json.c_str());
            };
            const int64_t listenerId = mason_events::Add(entry.contentUI, type, listener);
            if (listenerId != 0) entry.listeners.emplace_back(type, listenerId);
        }

        void RemoveMasonEventType(NodeEntry& entry, std::wstring_view type)
        {
            if (!entry.contentUI) return;
            std::erase_if(entry.listeners, [&](auto const& pair)
            {
                if (std::wstring_view(pair.first) != type) return false;
                mason_events::Remove(entry.contentUI, pair.first, pair.second);
                return true;
            });
        }

        void SetEventMask(NodeEntry& entry, uint32_t newMask)
        {
            if (entry.eventMask == newMask) return;
            const uint32_t oldMask = entry.eventMask;
            const uint32_t added = newMask & ~oldMask;
            const uint32_t removed = oldMask & ~newMask;

            if (removed & kEvtClick) RemoveMasonEventType(entry, L"click");
            if (removed & kEvtPointer)
            {
                RemoveMasonEventType(entry, L"pointerdown");
                RemoveMasonEventType(entry, L"pointermove");
                RemoveMasonEventType(entry, L"pointerup");
                RemoveMasonEventType(entry, L"pointercancel");
            }
            if (removed & kEvtHover)
            {
                RemoveMasonEventType(entry, L"pointerenter");
                RemoveMasonEventType(entry, L"pointerleave");
            }
            if (removed & kEvtInput)
            {
                RemoveMasonEventType(entry, L"input");
                RemoveMasonEventType(entry, L"change");
            }
            if (removed & kEvtFocus)
            {
                RemoveMasonEventType(entry, L"focus");
                RemoveMasonEventType(entry, L"blur");
            }
            if (removed & kEvtScroll)
            {
                RemoveMasonEventType(entry, L"scroll");
                RemoveMasonEventType(entry, L"scrollend");
            }
            if ((removed & kEvtLayout) && entry.sizeChangedHooked)
            {
                if (auto fe = entry.outerUI ? entry.outerUI.try_as<mux::FrameworkElement>() : nullptr)
                {
                    fe.SizeChanged(entry.sizeChangedToken);
                }
                entry.sizeChangedHooked = false;
            }
            if (removed & kEvtKey)
            {
                RemoveMasonEventType(entry, L"keydown");
                RemoveMasonEventType(entry, L"keyup");
            }

            if (added & kEvtClick) AddMasonEvent(entry, L"click");
            if (added & kEvtPointer)
            {
                AddMasonEvent(entry, L"pointerdown");
                AddMasonEvent(entry, L"pointermove");
                AddMasonEvent(entry, L"pointerup");
                AddMasonEvent(entry, L"pointercancel");
            }
            if (added & kEvtHover)
            {
                AddMasonEvent(entry, L"pointerenter");
                AddMasonEvent(entry, L"pointerleave");
            }
            if (added & kEvtInput)
            {
                AddMasonEvent(entry, L"input");
                AddMasonEvent(entry, L"change");
            }
            if (added & kEvtFocus)
            {
                AddMasonEvent(entry, L"focus");
                AddMasonEvent(entry, L"blur");
            }
            if (added & kEvtScroll)
            {
                AddMasonEvent(entry, L"scroll");
                AddMasonEvent(entry, L"scrollend");
            }
            if ((added & kEvtLayout) && !entry.sizeChangedHooked)
            {
                if (auto fe = entry.outerUI ? entry.outerUI.try_as<mux::FrameworkElement>() : nullptr)
                {
                    const uint32_t nodeId = entry.id;
                    std::weak_ptr<State> weakState = weak_from_this();
                    auto weakNode = winrt::make_weak(entry.node);
                    entry.sizeChangedToken = fe.SizeChanged([weakState, weakNode, nodeId](auto&&, mux::SizeChangedEventArgs const& args)
                    {
                        auto state = weakState.lock();
                        if (!state || !state->eventCallback) return;
                        float x = 0.0f, y = 0.0f;
                        const auto sz = args.NewSize();
                        if (auto node = weakNode.get())
                        {
                            auto* impl = winrt::get_self<native::Node>(node);
                            x = impl->ArrangeX;
                            y = impl->ArrangeY;
                        }
                        std::string json;
                        json.reserve(96);
                        json += "{\"type\":\"layout\",\"x\":"; AppendJsonDouble(json, x);
                        json += ",\"y\":"; AppendJsonDouble(json, y);
                        json += ",\"width\":"; AppendJsonDouble(json, sz.Width);
                        json += ",\"height\":"; AppendJsonDouble(json, sz.Height);
                        json.push_back('}');
                        state->EmitEvent(nodeId, "layout", json.c_str());
                    });
                    entry.sizeChangedHooked = true;
                }
            }
            if (added & kEvtKey)
            {
                AddMasonEvent(entry, L"keydown");
                AddMasonEvent(entry, L"keyup");
            }

            entry.eventMask = newMask;
        }

        void CreateNode(uint32_t nodeId, uint8_t kind, uint8_t subkind, uint16_t nodeFlags)
        {
            if (nodes.contains(nodeId)) DestroyNode(nodeId);

            NodeEntry entry;
            entry.id = nodeId;
            entry.kind = kind;
            entry.subkind = subkind;
            entry.flags = nodeFlags;

            const bool isAnonymous = (nodeFlags & 1u) != 0;

            switch (kind)
            {
            case kKindView:
            {
                nsm::View v;
                entry.outerUI = v;
                entry.contentUI = v;
                entry.masonElement = v;
                break;
            }
            case kKindText:
            {
                nsm::Text t;
                if (isAnonymous) t.IsAnonymous(true);
                entry.outerUI = t;
                entry.contentUI = t;
                entry.masonElement = t;
                break;
            }
            case kKindTextNode:
            {
                nsm::TextNode tn;
                entry.outerUI = tn;
                entry.contentUI = tn;
                entry.masonElement = tn;
                break;
            }
            case kKindImage:
            {
                nsm::Image img;
                entry.outerUI = img;
                entry.contentUI = img;
                entry.masonElement = img;
                break;
            }
            case kKindScroll:
            {
                nsm::View inner;
                muxc::ScrollViewer sv;
                sv.HorizontalContentAlignment(mux::HorizontalAlignment::Left);
                sv.VerticalContentAlignment(mux::VerticalAlignment::Top);
                sv.HorizontalScrollMode(muxc::ScrollMode::Disabled);
                sv.HorizontalScrollBarVisibility(muxc::ScrollBarVisibility::Disabled);
                sv.VerticalScrollMode(muxc::ScrollMode::Enabled);
                sv.VerticalScrollBarVisibility(muxc::ScrollBarVisibility::Auto);
                sv.Content(inner);
                entry.scrollViewer = sv;
                entry.outerUI = sv;
                entry.contentUI = inner;
                entry.masonElement = inner;
                entry.node = entry.masonElement.Node();
                auto* impl = winrt::get_self<native::Node>(entry.node);
                if (uint8_t* style = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
                {
                    style[mason_style_keys::kOverflowX] = 1; // hidden
                    style[mason_style_keys::kOverflowY] = 4; // auto
                }
                break;
            }
            case kKindButton:
            {
                nsm::Text btn = nsm::Text::CreateButton();
                entry.outerUI = btn;
                entry.contentUI = btn;
                entry.masonElement = btn;
                break;
            }
            case kKindInput:
            {
                nsm::Input inp;
                if (subkind != 0) inp.Type(static_cast<int32_t>(subkind));
                entry.outerUI = inp;
                entry.contentUI = inp;
                entry.masonElement = inp;
                break;
            }
            case kKindTextArea:
            {
                nsm::TextArea ta;
                entry.outerUI = ta;
                entry.contentUI = ta;
                entry.masonElement = ta;
                break;
            }
            case kKindList:
            {
                nsm::List list(subkind != 0);
                entry.outerUI = list;
                entry.contentUI = list;
                entry.masonElement = list;
                break;
            }
            case kKindLi:
            {
                nsm::Li li;
                entry.outerUI = li;
                entry.contentUI = li;
                entry.masonElement = li;
                break;
            }
            case kKindBr:
            {
                nsm::Br br;
                entry.outerUI = br;
                entry.contentUI = br;
                entry.masonElement = br;
                break;
            }
            case kKindForeign:
            default:
            {
                nsm::View host;
                entry.outerUI = host;
                entry.contentUI = host;
                entry.masonElement = host;
                break;
            }
            }

            if (!entry.node && entry.masonElement)
            {
                entry.node = entry.masonElement.Node();
            }

            if (isAnonymous && entry.node)
            {
                auto* impl = winrt::get_self<native::Node>(entry.node);
                mason_node_set_anonymous(impl->MasonPtr(), impl->NodePtr(), true);
            }

            nodes.emplace(nodeId, std::move(entry));
        }

        void DestroyNode(uint32_t nodeId)
        {
            auto it = nodes.find(nodeId);
            if (it == nodes.end()) return;
            NodeEntry entry = std::move(it->second);
            nodes.erase(it);

            UnhookEvents(entry);

            if (entry.parentId != 0)
            {
                auto pit = nodes.find(entry.parentId);
                if (pit != nodes.end() && pit->second.contentUI && entry.outerUI)
                {
                    mason_content::Remove(pit->second.contentUI, entry.outerUI);
                }
            }
            if (entry.foreignChild && entry.contentUI)
            {
                if (auto panel = entry.contentUI.try_as<muxc::Panel>())
                {
                    native::Css::RemoveChild(panel, entry.foreignChild);
                }
                entry.foreignChild = nullptr;
            }
            if (entry.scrollViewer)
            {
                entry.scrollViewer.Content(nullptr);
            }
            if (entry.contentUI)
            {
                mason_content::Clear(entry.contentUI);
                mason_scroll::Release(entry.contentUI);
            }
        }

        void InsertChild(uint32_t parentId, uint32_t childId, int32_t index)
        {
            auto pit = nodes.find(parentId);
            auto cit = nodes.find(childId);
            if (pit == nodes.end() || cit == nodes.end()) return;
            auto& parent = pit->second;
            auto& child = cit->second;
            if (!parent.contentUI || !child.outerUI) return;

            if (child.parentId != 0 && child.parentId != parentId)
            {
                auto oldIt = nodes.find(child.parentId);
                if (oldIt != nodes.end() && oldIt->second.contentUI)
                {
                    mason_content::Remove(oldIt->second.contentUI, child.outerUI);
                }
            }
            mason_content::Insert(parent.contentUI, child.outerUI, index);
            child.parentId = parentId;
        }

        void RemoveChild(uint32_t parentId, uint32_t childId)
        {
            auto pit = nodes.find(parentId);
            auto cit = nodes.find(childId);
            if (pit == nodes.end() || cit == nodes.end()) return;
            auto& parent = pit->second;
            auto& child = cit->second;
            if (parent.contentUI && child.outerUI)
            {
                mason_content::Remove(parent.contentUI, child.outerUI);
            }
            if (child.parentId == parentId) child.parentId = 0;
        }

        int32_t SetForeignElement(uint32_t nodeId, mux::UIElement const& element)
        {
            auto it = nodes.find(nodeId);
            if (it == nodes.end()) return -1;
            auto& entry = it->second;
            auto panel = entry.contentUI ? entry.contentUI.try_as<muxc::Panel>() : nullptr;
            if (!panel) return -2;

            if (entry.foreignChild)
            {
                native::Css::RemoveChild(panel, entry.foreignChild);
                entry.foreignChild = nullptr;
            }
            if (element)
            {
                native::Css::ReparentChild(panel, element, 0);
                entry.foreignChild = element;
            }
            return 0;
        }

        int32_t Exec(const uint8_t* cmd_ptr, uint32_t cmd_len, const uint8_t* str_ptr, uint32_t str_len)
        {
            if (!cmd_ptr || cmd_len < 8u) return -1;
            const uint32_t magic = ReadLE<uint32_t>(cmd_ptr);
            const uint16_t version = ReadLE<uint16_t>(cmd_ptr + 4u);
            if (magic != kProtocolMagic) return -2;
            if (version != kProtocolVersion) return -3;

            uint32_t pos = 8u;
            int32_t executed = 0;

            while (pos < cmd_len)
            {
                if (pos + 8u > cmd_len) return -4;
                const uint8_t opcode = cmd_ptr[pos];
                const uint8_t flags = cmd_ptr[pos + 1u];
                const uint16_t extra = ReadLE<uint16_t>(cmd_ptr + pos + 2u);
                const uint32_t nodeId = ReadLE<uint32_t>(cmd_ptr + pos + 4u);
                (void)flags;

                switch (opcode)
                {
                case kOpCreateNode:
                {
                    if (pos + 12u > cmd_len) return -4;
                    const uint8_t kind = cmd_ptr[pos + 8u];
                    const uint8_t subkind = cmd_ptr[pos + 9u];
                    const uint16_t nodeFlags = ReadLE<uint16_t>(cmd_ptr + pos + 10u);
                    CreateNode(nodeId, kind, subkind, nodeFlags);
                    pos += 12u;
                    break;
                }
                case kOpDestroyNode:
                {
                    DestroyNode(nodeId);
                    pos += 8u;
                    break;
                }
                case kOpInsertChild:
                {
                    if (pos + 16u > cmd_len) return -4;
                    const uint32_t childId = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    const int32_t index = ReadLE<int32_t>(cmd_ptr + pos + 12u);
                    InsertChild(nodeId, childId, index);
                    pos += 16u;
                    break;
                }
                case kOpRemoveChild:
                {
                    if (pos + 12u > cmd_len) return -4;
                    const uint32_t childId = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    RemoveChild(nodeId, childId);
                    pos += 12u;
                    break;
                }
                case kOpWriteStyleBytes:
                {
                    if (pos + 12u > cmd_len) return -4;
                    const uint16_t styleOffset = ReadLE<uint16_t>(cmd_ptr + pos + 8u);
                    const uint16_t byteLen = ReadLE<uint16_t>(cmd_ptr + pos + 10u);
                    const uint32_t paddedLen = (static_cast<uint32_t>(byteLen) + 3u) & ~3u;
                    if (pos + 12u + paddedLen > cmd_len) return -4;
                    if (static_cast<uint32_t>(styleOffset) + static_cast<uint32_t>(byteLen) > mason_style_keys::kStyleBufferSize) return -6;
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.node && byteLen > 0)
                    {
                        auto* impl = winrt::get_self<native::Node>(it->second.node);
                        if (uint8_t* data = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
                        {
                            std::memcpy(data + styleOffset, cmd_ptr + pos + 12u, byteLen);
                        }
                    }
                    pos += 12u + paddedLen;
                    break;
                }
                case kOpCommitStyle:
                {
                    if (pos + 24u > cmd_len) return -4;
                    const uint32_t d0 = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    const uint32_t d1 = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                    const uint32_t d2 = ReadLE<uint32_t>(cmd_ptr + pos + 16u);
                    const uint32_t d3 = ReadLE<uint32_t>(cmd_ptr + pos + 20u);
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.masonElement)
                    {
                        it->second.masonElement.SyncStyle(
                            static_cast<int32_t>(d0),
                            static_cast<int32_t>(d1),
                            static_cast<int32_t>(d2),
                            static_cast<int32_t>(d3));
                    }
                    pos += 24u;
                    break;
                }
                case kOpApplyCssDecls:
                {
                    if (pos + 16u > cmd_len) return -4;
                    const uint32_t strOffset = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    const uint32_t sLen = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                    if (sLen > 0 && (!str_ptr || !SliceValid(strOffset, sLen, str_len))) return -6;
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.node && it->second.masonElement)
                    {
                        auto& entry = it->second;
                        auto* impl = winrt::get_self<native::Node>(entry.node);
                        if (uint8_t* data = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
                        {
                            const std::string css = sLen > 0
                                ? std::string(reinterpret_cast<const char*>(str_ptr + strOffset), sLen)
                                : std::string{};
                            const auto [vw, vh] = mason_steps::ViewportFor(entry.contentUI, css);
                            uint32_t current = 0;
                            std::memcpy(&current, data + mason_style_keys::kFontColor, sizeof(current));
                            if (!current) current = 0xFF000000u;
                            float em = 16.0f;
                            if (data[mason_style_keys::kFontSizeState] != 0 && data[mason_style_keys::kFontSizeType] == 0)
                            {
                                float fs = 0.0f;
                                std::memcpy(&fs, data + mason_style_keys::kFontSize, sizeof(fs));
                                if (fs > 0.0f) em = fs;
                            }
                            constexpr float rem = 16.0f;
                            uint64_t state[2]{};
                            char* rest = mason_css_apply_declarations(
                                css.c_str(), em, rem, vw, vh, 1.0f, current, data,
                                mason_style_keys::kStyleBufferSize, state);
                            bool hasRest = false;
                            if (rest)
                            {
                                const std::string_view restView(rest);
                                hasRest = !restView.empty();
                                if (hasRest) ApplyRestCss(entry.contentUI, impl->MasonPtr(), impl->NodePtr(), data, state, restView, current, em, rem);
                                mason_util_destroy_string(rest);
                            }
                            if ((state[0] | state[1]) != 0)
                            {
                                entry.masonElement.SyncStyle(
                                    static_cast<int32_t>(static_cast<uint32_t>(state[0])),
                                    static_cast<int32_t>(static_cast<uint32_t>(state[0] >> 32)),
                                    static_cast<int32_t>(static_cast<uint32_t>(state[1])),
                                    static_cast<int32_t>(static_cast<uint32_t>(state[1] >> 32)));
                            }
                            else if (hasRest && entry.contentUI)
                            {
                                entry.contentUI.InvalidateArrange();
                            }
                        }
                    }
                    pos += 16u;
                    break;
                }
                case kOpSetText:
                {
                    if (pos + 16u > cmd_len) return -4;
                    const uint32_t strOffset = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    const uint32_t sLen = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                    if (sLen > 0 && (!str_ptr || !SliceValid(strOffset, sLen, str_len))) return -6;
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.contentUI)
                    {
                        const winrt::hstring text = sLen > 0 ? Utf8ToHstring(str_ptr + strOffset, sLen) : winrt::hstring{};
                        auto& entry = it->second;
                        if (entry.kind == kKindText || entry.kind == kKindButton)
                        {
                            entry.contentUI.as<nsm::Text>().Content(text);
                        }
                        else if (entry.kind == kKindTextNode)
                        {
                            entry.contentUI.as<nsm::TextNode>().Data(text);
                        }
                        else if (entry.kind == kKindInput)
                        {
                            entry.contentUI.as<nsm::Input>().Value(text);
                        }
                        else if (entry.kind == kKindTextArea)
                        {
                            entry.contentUI.as<nsm::TextArea>().Value(text);
                        }
                    }
                    pos += 16u;
                    break;
                }
                case kOpSetImageSrc:
                {
                    if (pos + 16u > cmd_len) return -4;
                    const uint32_t strOffset = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    const uint32_t sLen = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                    if (sLen > 0 && (!str_ptr || !SliceValid(strOffset, sLen, str_len))) return -6;
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.kind == kKindImage && it->second.contentUI)
                    {
                        const winrt::hstring src = sLen > 0 ? Utf8ToHstring(str_ptr + strOffset, sLen) : winrt::hstring{};
                        it->second.contentUI.as<nsm::Image>().Source(src);
                    }
                    pos += 16u;
                    break;
                }
                case kOpSetScrollOptions:
                {
                    if (pos + 20u > cmd_len) return -4;
                    const uint32_t scrollFlags = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    const float scrollX = ReadLE<float>(cmd_ptr + pos + 12u);
                    const float scrollY = ReadLE<float>(cmd_ptr + pos + 16u);
                    if (auto it = nodes.find(nodeId); it != nodes.end())
                    {
                        auto& entry = it->second;
                        const bool allowX = (scrollFlags & 1u) != 0;
                        const bool allowY = (scrollFlags & 2u) != 0;
                        const bool showIndicator = (scrollFlags & 4u) != 0;
                        if (entry.node)
                        {
                            auto* impl = winrt::get_self<native::Node>(entry.node);
                            if (uint8_t* style = mason_style_prepare_mut_ptr(impl->MasonPtr(), impl->NodePtr()))
                            {
                                style[mason_style_keys::kOverflowX] = allowX ? 4 : 1;
                                style[mason_style_keys::kOverflowY] = allowY ? 4 : 1;
                            }
                        }
                        if (auto sv = entry.scrollViewer ? entry.scrollViewer : mason_scroll::ScrollerOf(entry.contentUI))
                        {
                            sv.HorizontalScrollMode(allowX ? muxc::ScrollMode::Enabled : muxc::ScrollMode::Disabled);
                            sv.VerticalScrollMode(allowY ? muxc::ScrollMode::Enabled : muxc::ScrollMode::Disabled);
                            sv.HorizontalScrollBarVisibility(!allowX ? muxc::ScrollBarVisibility::Disabled
                                : (showIndicator ? muxc::ScrollBarVisibility::Auto : muxc::ScrollBarVisibility::Hidden));
                            sv.VerticalScrollBarVisibility(!allowY ? muxc::ScrollBarVisibility::Disabled
                                : (showIndicator ? muxc::ScrollBarVisibility::Auto : muxc::ScrollBarVisibility::Hidden));
                        }
                        if ((extra & 1u) != 0 && entry.contentUI)
                        {
                            mason_scroll::ScrollTo(entry.contentUI, scrollX, scrollY, (extra & 2u) != 0, false);
                        }
                    }
                    pos += 20u;
                    break;
                }
                case kOpSetInputProp:
                {
                    if (pos + 20u > cmd_len) return -4;
                    const uint16_t propId = ReadLE<uint16_t>(cmd_ptr + pos + 8u);
                    const uint16_t intVal = ReadLE<uint16_t>(cmd_ptr + pos + 10u);
                    const uint32_t strOffset = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                    const uint32_t sLen = ReadLE<uint32_t>(cmd_ptr + pos + 16u);
                    if (sLen > 0 && (!str_ptr || !SliceValid(strOffset, sLen, str_len))) return -6;
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.contentUI)
                    {
                        auto& entry = it->second;
                        auto strVal = [&]() -> winrt::hstring
                        {
                            return sLen > 0 ? Utf8ToHstring(str_ptr + strOffset, sLen) : winrt::hstring{};
                        };
                        switch (propId)
                        {
                        case 1: // value
                            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Value(strVal());
                            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().Value(strVal());
                            break;
                        case 2: // placeholder
                            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Placeholder(strVal());
                            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().Placeholder(strVal());
                            break;
                        case 3: // disabled
                            mason_focus::SetDisabled(entry.contentUI, intVal != 0);
                            break;
                        case 4: // readonly
                            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().ReadOnly(intVal != 0);
                            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().ReadOnly(intVal != 0);
                            break;
                        case 5: // secure
                            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Type(intVal != 0 ? 4 : 0);
                            break;
                        case 6: // multiline
                            // TextArea is inherently multiline; Input stays single-line unless swapped.
                            break;
                        case 7: // maxLength
                        {
                            const int32_t maxLen = intVal == 0xFFFFu ? -1 : static_cast<int32_t>(intVal);
                            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().MaxLength(maxLen);
                            else if (entry.kind == kKindTextArea) entry.contentUI.as<nsm::TextArea>().MaxLength(maxLen);
                            break;
                        }
                        case 8: // checked
                            if (entry.kind == kKindInput) entry.contentUI.as<nsm::Input>().Checked(intVal != 0);
                            break;
                        case 9: // focus
                            if (intVal != 0) mason_focus::Focus(entry.contentUI);
                            else mason_focus::Blur(entry.contentUI);
                            break;
                        default:
                            break;
                        }
                    }
                    pos += 20u;
                    break;
                }
                case kOpSetEventMask:
                {
                    if (pos + 12u > cmd_len) return -4;
                    const uint32_t eventMask = ReadLE<uint32_t>(cmd_ptr + pos + 8u);
                    if (auto it = nodes.find(nodeId); it != nodes.end())
                    {
                        SetEventMask(it->second, eventMask);
                    }
                    pos += 12u;
                    break;
                }
                case kOpLayoutRoot:
                {
                    if (pos + 20u > cmd_len) return -4;
                    const float availW = ReadLE<float>(cmd_ptr + pos + 8u);
                    const float availH = ReadLE<float>(cmd_ptr + pos + 12u);
                    const float dpiScale = ReadLE<float>(cmd_ptr + pos + 16u);
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.outerUI && it->second.node)
                    {
                        auto& entry = it->second;
                        auto* impl = winrt::get_self<native::Node>(entry.node);
                        if (dpiScale > 0.0f && std::isfinite(dpiScale))
                        {
                            mason_set_device_scale(impl->MasonPtr(), dpiScale);
                            mason_visual::g_computeScale = dpiScale;
                        }
                        mason_content::Flush();
                        mason_leaf::FlushBeforeCompute();
                        const float inf = std::numeric_limits<float>::infinity();
                        const winrt::Windows::Foundation::Size avail{
                            availW < 0.0f ? inf : availW,
                            availH < 0.0f ? inf : availH
                        };
                        entry.outerUI.Measure(avail);
                        entry.outerUI.InvalidateArrange();
                    }
                    pos += 20u;
                    break;
                }
                case kOpSetPseudoState:
                {
                    if (pos + 12u > cmd_len) return -4;
                    const uint16_t pseudoMask = ReadLE<uint16_t>(cmd_ptr + pos + 8u);
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.node)
                    {
                        auto& entry = it->second;
                        const uint32_t oldMask = entry.node.PseudoStates();
                        if (oldMask != static_cast<uint32_t>(pseudoMask))
                        {
                            entry.node.PseudoStates(static_cast<uint32_t>(pseudoMask));
                            if (entry.masonElement)
                            {
                                namespace st = mason_state_keys;
                                if (entry.node.IsDirty())
                                {
                                    constexpr auto full = mason_leaf::StyleDirty{
                                        mason_leaf::kLayoutKeys[0] | mason_leaf::kTextKeys[0],
                                        mason_leaf::kLayoutKeys[1] | mason_leaf::kTextKeys[1],
                                        mason_leaf::kLayoutKeys[2] | mason_leaf::kTextKeys[2],
                                        mason_leaf::kLayoutKeys[3] | mason_leaf::kTextKeys[3],
                                    };
                                    entry.masonElement.SyncStyle(
                                        static_cast<int32_t>(full[0]),
                                        static_cast<int32_t>(full[1]),
                                        static_cast<int32_t>(full[2]),
                                        static_cast<int32_t>(full[3]));
                                }
                                else
                                {
                                    constexpr auto visual = mason_leaf::StateFlags({
                                        { st::kBorderStyle, st::kBorderColor },
                                        { st::kFontColor, st::kDecorationColor },
                                        { st::kBackgroundColor, st::kBackgroundColor },
                                        { st::kDecorationStyle, st::kDecorationStyle },
                                        { st::kDecorationThickness, st::kTextShadows },
                                        { st::kOutline, st::kOutline },
                                    });
                                    entry.masonElement.SyncStyle(
                                        static_cast<int32_t>(visual[0]),
                                        static_cast<int32_t>(visual[1]),
                                        static_cast<int32_t>(visual[2]),
                                        static_cast<int32_t>(visual[3]));
                                }
                            }
                        }
                    }
                    pos += 12u;
                    break;
                }
                case kOpSetAria:
                {
                    if (pos + 20u > cmd_len) return -4;
                    const uint16_t propId = ReadLE<uint16_t>(cmd_ptr + pos + 8u);
                    const uint32_t strOffset = ReadLE<uint32_t>(cmd_ptr + pos + 12u);
                    const uint32_t sLen = ReadLE<uint32_t>(cmd_ptr + pos + 16u);
                    if (sLen > 0 && (!str_ptr || !SliceValid(strOffset, sLen, str_len))) return -6;
                    if (auto it = nodes.find(nodeId); it != nodes.end() && it->second.contentUI)
                    {
                        const winrt::hstring raw = sLen > 0 ? Utf8ToHstring(str_ptr + strOffset, sLen) : winrt::hstring{};
                        if (propId == 0)
                        {
                            const std::wstring_view view{ raw };
                            size_t sep = view.find(L'\x1f');
                            if (sep == std::wstring_view::npos) sep = view.find(L'=');
                            if (sep != std::wstring_view::npos && sep > 0)
                            {
                                mason_aria::Set(
                                    it->second.contentUI,
                                    winrt::hstring{ view.substr(0, sep) },
                                    winrt::hstring{ view.substr(sep + 1) });
                            }
                        }
                        else if (const winrt::hstring name = AriaAttrName(propId); !name.empty())
                        {
                            mason_aria::Set(it->second.contentUI, name, raw);
                        }
                    }
                    pos += 20u;
                    break;
                }
                default:
                    return -5;
                }

                ++executed;
            }

            return executed;
        }
    };

    struct ContextHolder
    {
        std::shared_ptr<State> state{ std::make_shared<State>() };
    };

    void* CreateContext() noexcept
    {
        try
        {
            return new ContextHolder();
        }
        catch (...)
        {
            return nullptr;
        }
    }

    void DestroyContext(void* ctx) noexcept
    {
        if (!ctx) return;
        try
        {
            delete static_cast<ContextHolder*>(ctx);
        }
        catch (...)
        {
        }
    }

    int32_t ExecContext(void* ctx, const uint8_t* cmd_ptr, uint32_t cmd_len, const uint8_t* str_ptr, uint32_t str_len) noexcept
    {
        if (!ctx) return -1;
        try
        {
            auto* holder = static_cast<ContextHolder*>(ctx);
            return holder->state->Exec(cmd_ptr, cmd_len, str_ptr, str_len);
        }
        catch (...)
        {
            return -99;
        }
    }

    void* GetUiAbi(void* ctx, uint32_t node_id) noexcept
    {
        if (!ctx) return nullptr;
        try
        {
            auto* holder = static_cast<ContextHolder*>(ctx);
            auto it = holder->state->nodes.find(node_id);
            if (it == holder->state->nodes.end() || !it->second.outerUI) return nullptr;
            winrt::Windows::Foundation::IInspectable insp = it->second.outerUI;
            return winrt::detach_abi(insp);
        }
        catch (...)
        {
            return nullptr;
        }
    }

    int32_t SetForeignUiAbi(void* ctx, uint32_t node_id, void* ui_inspectable_abi) noexcept
    {
        if (!ctx) return -1;
        try
        {
            auto* holder = static_cast<ContextHolder*>(ctx);
            mux::UIElement element{ nullptr };
            if (ui_inspectable_abi)
            {
                winrt::Windows::Foundation::IInspectable insp{ nullptr };
                winrt::copy_from_abi(insp, ui_inspectable_abi);
                element = insp.try_as<mux::UIElement>();
                if (!element) return -2;
            }
            return holder->state->SetForeignElement(node_id, element);
        }
        catch (...)
        {
            return -99;
        }
    }

    void SetEventCallback(void* ctx, EventCallback cb, void* user_ctx) noexcept
    {
        if (!ctx) return;
        auto* holder = static_cast<ContextHolder*>(ctx);
        holder->state->eventCallback = cb;
        holder->state->eventUserCtx = user_ctx;
    }

    int32_t GetRect(void* ctx, uint32_t node_id, float* out_xywh4) noexcept
    {
        if (!ctx || !out_xywh4) return -1;
        try
        {
            auto* holder = static_cast<ContextHolder*>(ctx);
            auto it = holder->state->nodes.find(node_id);
            if (it == holder->state->nodes.end() || !it->second.node) return -1;
            std::vector<winrt::Windows::Foundation::Rect> frames;
            winrt::get_self<native::Node>(it->second.node)->ShallowFrames(frames);
            if (frames.empty())
            {
                out_xywh4[0] = out_xywh4[1] = out_xywh4[2] = out_xywh4[3] = 0.0f;
            }
            else
            {
                out_xywh4[0] = frames[0].X;
                out_xywh4[1] = frames[0].Y;
                out_xywh4[2] = frames[0].Width;
                out_xywh4[3] = frames[0].Height;
            }
            return 0;
        }
        catch (...)
        {
            return -99;
        }
    }

    int32_t GetScrollOffset(void* ctx, uint32_t node_id, float* out_xy2) noexcept
    {
        if (!ctx || !out_xy2) return -1;
        try
        {
            auto* holder = static_cast<ContextHolder*>(ctx);
            auto it = holder->state->nodes.find(node_id);
            if (it == holder->state->nodes.end() || !it->second.contentUI) return -1;
            out_xy2[0] = static_cast<float>(mason_scroll::Offset(it->second.contentUI, false));
            out_xy2[1] = static_cast<float>(mason_scroll::Offset(it->second.contentUI, true));
            return 0;
        }
        catch (...)
        {
            return -99;
        }
    }

    uint32_t Version() noexcept
    {
        return kProtocolVersion;
    }
}

namespace winrt::NativeScript::Mason::implementation
{
    BatchExecutor::BatchExecutor()
        : m_state(std::make_shared<mason_batch::State>())
    {
    }

    BatchExecutor::~BatchExecutor()
    {
        if (m_state) m_state->ClearAll();
    }

    int32_t BatchExecutor::Exec(
        winrt::Windows::Storage::Streams::IBuffer const& cmdBuffer,
        int32_t byteLength,
        hstring const& stringBlob)
    {
        if (!cmdBuffer || byteLength <= 0) return -1;
        uint8_t* ptr = nullptr;
        auto access = cmdBuffer.try_as<mason_buf::IBufferByteAccess>();
        if (!access || FAILED(access->Buffer(&ptr)) || !ptr) return -1;
        const uint32_t cap = cmdBuffer.Capacity();
        const uint32_t len = (std::min)(static_cast<uint32_t>(byteLength), cap);
        const std::string utf8 = stringBlob.empty() ? std::string{} : winrt::to_string(stringBlob);
        return m_state->Exec(
            ptr,
            len,
            reinterpret_cast<const uint8_t*>(utf8.data()),
            static_cast<uint32_t>(utf8.size()));
    }

    winrt::xaml::UIElement BatchExecutor::GetElement(uint32_t nodeId)
    {
        auto it = m_state->nodes.find(nodeId);
        return it != m_state->nodes.end() ? it->second.outerUI : nullptr;
    }

    int32_t BatchExecutor::SetForeignElement(uint32_t nodeId, winrt::xaml::UIElement const& element)
    {
        return m_state->SetForeignElement(nodeId, element);
    }
}
