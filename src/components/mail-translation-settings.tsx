import { PasswordInput } from "./password-input";
import { t } from "@/lib/i18n";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Check, ChevronDown, LoaderCircle, RefreshCw } from "lucide-react";
import { Alert, AlertDescription } from "./ui/alert";
import { call } from "@/lib/api";
import {
  translationLanguages,
  translationProvider,
  translationProviders,
  type TranslationModel,
  type TranslationConfig,
} from "@/lib/mail-translation";
import { Button, ButtonLabel } from "./ui/button";
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardContent,
} from "./ui/card";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldTitle,
} from "./ui/field";
import { Input } from "./ui/input";
import { SelectField, SelectOption } from "./ui/select-field";
import { Separator } from "./ui/separator";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import {
  Command,
  CommandInput,
  CommandList,
  CommandEmpty,
  CommandGroup,
  CommandItem,
} from "./ui/command";

const empty: TranslationConfig = {
  baseUrl: "",
  model: "",
  targetLanguage: "zh-CN",
  revision: "",
  hasApiKey: false,
};
export function MailTranslationSettings() {
  const [config, setConfig] = useState<TranslationConfig>(empty);
  const [provider, setProvider] = useState("custom");
  const [models, setModels] = useState<TranslationModel[]>([]);
  const [modelsOpen, setModelsOpen] = useState(false);
  const [modelsError, setModelsError] = useState("");
  const activeModels = useRef("");
  const [saved, setSaved] = useState<TranslationConfig | null>(null);
  const [key, setKey] = useState("");
  const [clearKey, setClearKey] = useState(false);
  const [operation, setOperation] = useState<
    "save" | "discover" | "clearCache" | null
  >(null);
  const busy = operation !== null;
  const loadingModels = operation === "discover";
  const saving = operation === "save";
  const clearingCache = operation === "clearCache";
  const [ready, setReady] = useState(false);
  const mounted = useRef(true);
  useEffect(() => {
    let live = true;
    mounted.current = true;
    void call<TranslationConfig | null>("get_translation_settings")
      .then((c) => {
        if (live) {
          setProvider(translationProvider(c?.baseUrl || ""));
          setSaved(c);
          setConfig(c || empty);
          setReady(true);
        }
      })
      .catch((e) => toast.error(String(e)));
    return () => {
      live = false;
      mounted.current = false;
      if (activeModels.current)
        void call("cancel_translation", {
          requestId: activeModels.current,
        }).catch(() => {});
      activeModels.current = "";
    };
  }, []);
  async function save() {
    if (busy) return;
    setOperation("save");
    try {
      const next = await call<TranslationConfig>("save_translation_settings", {
        config,
        apiKey: key,
        clearKey,
      });
      setSaved(next);
      setConfig(next);
      setKey("");
      setClearKey(false);
      window.dispatchEvent(new Event("anser-translation-config-changed"));
      toast.success(t("ai.settings.modelSettingsSaved"));
    } catch (e) {
      toast.error(String(e));
    } finally {
      setOperation(null);
    }
  }
  const sameAddress =
    !!saved && config.baseUrl.trim().replace(/\/+$/, "") === saved.baseUrl;
  const dirty =
    (saved ? !sameAddress : !!config.baseUrl.trim()) ||
    config.model.trim() !== (saved?.model ?? empty.model) ||
    config.targetLanguage !== (saved?.targetLanguage ?? empty.targetLanguage) ||
    !!key ||
    clearKey;
  const translationConfigured = !!saved?.baseUrl.trim() && !!saved.model.trim();
  const controlColumn = "translation-settings-control";
  function changeAddress(baseUrl: string) {
    setConfig((previous) => ({ ...previous, baseUrl }));
    setProvider(translationProvider(baseUrl));
    setKey("");
    setClearKey(false);
    setModels([]);
    setModelsError("");
  }
  async function fetchModels() {
    if (busy || activeModels.current) return;
    const requestId = crypto.randomUUID();
    activeModels.current = requestId;
    setOperation("discover");
    setModelsError("");
    try {
      const result = await call<TranslationModel[]>("get_translation_models", {
        requestId,
        config,
        apiKey: key,
        clearKey,
      });
      if (mounted.current && activeModels.current === requestId) {
        setModels(result);
        setModelsOpen(true);
      }
    } catch (error) {
      if (mounted.current && activeModels.current === requestId)
        setModelsError(String(error));
    } finally {
      if (activeModels.current === requestId) {
        activeModels.current = "";
        if (mounted.current) {
          setOperation(null);
        }
      }
    }
  }
  function cancelModels() {
    const requestId = activeModels.current;
    activeModels.current = "";
    setOperation(null);
    if (requestId)
      void call("cancel_translation", { requestId }).catch((error) =>
        toast.error(String(error)),
      );
  }
  return (
    <Card className="translation-settings-card">
      <CardHeader>
        <CardTitle>{t("ai.settings.aiAssistant")}</CardTitle>
        <CardDescription>
          {t("ai.settings.translationSummariesWritingRepair")}
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form
          id="translation-settings"
          className="flex min-w-0 flex-col gap-6"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <FieldGroup className="gap-5">
            <Field className="translation-settings-field">
              <FieldContent>
                <FieldLabel htmlFor="translation-provider">
                  {t("ai.settings.modelService")}
                </FieldLabel>
              </FieldContent>
              <div className={controlColumn}>
                <SelectField
                  id="translation-provider"
                  className="w-full"
                  value={provider}
                  disabled={!ready || busy}
                  onValueChange={(value) => {
                    const next = translationProviders[value];
                    if (!next) return;
                    setProvider(value);
                    setKey("");
                    setClearKey(false);
                    setModels([]);
                    setModelsError("");
                    if (value !== "custom")
                      setConfig((previous) => ({
                        ...previous,
                        baseUrl: next.baseUrl,
                        model:
                          translationProvider(previous.baseUrl) === value
                            ? previous.model
                            : next.model,
                      }));
                  }}
                >
                  {Object.entries(translationProviders).map(([value, item]) => (
                    <SelectOption value={value} key={value}>
                      {t(item.name)}
                    </SelectOption>
                  ))}
                </SelectField>
              </div>
            </Field>
            <Field className="translation-settings-field">
              <FieldContent>
                <FieldLabel htmlFor="translation-url">
                  {t("ai.settings.serviceUrl")}
                </FieldLabel>
                <FieldDescription>
                  {t("ai.settings.baseUrlFullChat")}
                </FieldDescription>
              </FieldContent>
              <Input
                className={controlColumn}
                id="translation-url"
                value={config.baseUrl}
                placeholder="https://api.example.com/v1"
                required
                disabled={!ready || busy}
                onChange={(event) => changeAddress(event.target.value)}
              />
            </Field>
            <Field className="translation-settings-field">
              <FieldContent>
                <FieldLabel htmlFor="translation-key">
                  {t("ai.settings.apiKeyOptional")}
                </FieldLabel>
                <FieldDescription>
                  {t("ai.settings.keysKeptLocalKeychain")}
                </FieldDescription>
              </FieldContent>
              <div className={`${controlColumn} flex flex-col gap-2`}>
                <PasswordInput
                  id="translation-key"
                  autoComplete="new-password"
                  value={key}
                  disabled={!ready || busy}
                  placeholder={
                    clearKey
                      ? t("ai.settings.clearSavedKeySave")
                      : sameAddress && saved?.hasApiKey
                        ? t("ai.settings.savedLeaveBlankKeep")
                        : t("ai.settings.enterKeyServiceLocal")
                  }
                  onChange={(event) => {
                    setKey(event.target.value);
                    setClearKey(false);
                  }}
                />
                {sameAddress && saved?.hasApiKey && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="self-end"
                    disabled={busy}
                    onClick={() => {
                      setClearKey(!clearKey);
                      setKey("");
                    }}
                  >
                    {clearKey
                      ? t("ai.settings.keepSavedKey")
                      : t("ai.settings.clearKeySave")}
                  </Button>
                )}
              </div>
            </Field>
            <Field className="translation-settings-field">
              <FieldContent>
                <FieldLabel htmlFor="translation-model">
                  {t("ai.settings.modelName")}
                </FieldLabel>
                {models.length > 0 && (
                  <FieldDescription role="status">
                    {t("ai.settings.foundModels", { value0: models.length })}
                  </FieldDescription>
                )}
              </FieldContent>
              <div className={`${controlColumn} flex flex-col gap-2`}>
                <div className="flex min-w-0 items-center gap-2">
                  <Input
                    id="translation-model"
                    value={config.model}
                    placeholder={t("ai.settings.enterModelIdChoose")}
                    required
                    disabled={!ready || busy}
                    onChange={(event) =>
                      setConfig({ ...config, model: event.target.value })
                    }
                  />
                  <Popover open={modelsOpen} onOpenChange={setModelsOpen}>
                    <PopoverTrigger asChild>
                      <Button
                        type="button"
                        variant="outline"
                        size="icon"
                        disabled={!ready || busy}
                        aria-label={t("ai.settings.chooseModel")}
                        aria-expanded={modelsOpen}
                      >
                        <ChevronDown />
                      </Button>
                    </PopoverTrigger>
                    <PopoverContent
                      align="end"
                      className="w-80 max-w-[calc(100vw-2rem)] p-0"
                    >
                      <Command>
                        <CommandInput
                          placeholder={t("ai.settings.searchModels")}
                        />
                        <CommandList>
                          <CommandEmpty>
                            {models.length
                              ? t("ai.settings.noMatchingModelEnter")
                              : t("ai.settings.fetchModelListFirst")}
                          </CommandEmpty>
                          <CommandGroup>
                            {models.map((model) => (
                              <CommandItem
                                value={model.id}
                                keywords={[model.name]}
                                key={model.id}
                                onSelect={() => {
                                  setConfig((previous) => ({
                                    ...previous,
                                    model: model.id,
                                  }));
                                  setModelsOpen(false);
                                }}
                              >
                                <div className="flex min-w-0 flex-1 flex-col">
                                  <span className="break-all">
                                    {model.name}
                                  </span>
                                  {model.name !== model.id && (
                                    <span className="text-xs text-muted-foreground break-all">
                                      {model.id}
                                    </span>
                                  )}
                                </div>
                                {model.id === config.model && <Check />}
                              </CommandItem>
                            ))}
                          </CommandGroup>
                        </CommandList>
                      </Command>
                    </PopoverContent>
                  </Popover>
                </div>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="self-end"
                  disabled={
                    !ready || (busy && !loadingModels) || !config.baseUrl.trim()
                  }
                  onClick={() =>
                    loadingModels ? cancelModels() : void fetchModels()
                  }
                >
                  {loadingModels ? (
                    <LoaderCircle
                      data-icon="inline-start"
                      className="animate-spin"
                    />
                  ) : (
                    <RefreshCw data-icon="inline-start" />
                  )}
                  <ButtonLabel
                    reserve={[
                      t("ai.settings.fetchModelList"),
                      t("ai.settings.cancelDiscovery"),
                    ]}
                  >
                    {loadingModels
                      ? t("ai.settings.cancelDiscovery")
                      : t("ai.settings.fetchModelList")}
                  </ButtonLabel>
                </Button>
                {modelsError && (
                  <Alert variant="destructive">
                    <AlertDescription>{modelsError}</AlertDescription>
                  </Alert>
                )}
              </div>
            </Field>
          </FieldGroup>
          <Separator />
          <section
            className="flex flex-col gap-4"
            aria-labelledby="translation-preferences-title"
          >
            <div className="flex flex-col gap-1">
              <h3
                id="translation-preferences-title"
                className="text-sm font-semibold"
              >
                {t("ai.settings.translationPreferences")}
              </h3>
              {ready && !translationConfigured && (
                <p className="text-sm text-muted-foreground">
                  {t("ai.settings.saveModelConfigurationFirst")}
                </p>
              )}
            </div>
            <FieldGroup className="gap-5">
              <Field className="translation-settings-field">
                <FieldContent>
                  <FieldLabel htmlFor="translation-language">
                    {t("ai.settings.targetLanguage")}
                  </FieldLabel>
                </FieldContent>
                <div className={controlColumn}>
                  <SelectField
                    id="translation-language"
                    className="w-full"
                    value={config.targetLanguage}
                    disabled={!ready || busy || !translationConfigured}
                    onValueChange={(targetLanguage) =>
                      setConfig({ ...config, targetLanguage })
                    }
                  >
                    {Object.entries(translationLanguages).map(
                      ([value, label]) => (
                        <SelectOption key={value} value={value}>
                          {label}
                        </SelectOption>
                      ),
                    )}
                  </SelectField>
                </div>
              </Field>
              <Field className="translation-settings-field">
                <FieldContent>
                  <FieldTitle>{t("ai.settings.translationCache")}</FieldTitle>
                </FieldContent>
                <div className={controlColumn}>
                  <Button
                    type="button"
                    variant="outline"
                    disabled={!translationConfigured || busy}
                    aria-busy={clearingCache}
                    onClick={() => {
                      setOperation("clearCache");
                      void call("clear_translation_cache")
                        .then(async () => {
                          const next = await call<TranslationConfig | null>(
                            "get_translation_settings",
                          );
                          setSaved(next);
                          if (next)
                            setConfig((previous) => ({
                              ...previous,
                              revision: next.revision,
                              hasApiKey: next.hasApiKey,
                            }));
                          window.dispatchEvent(
                            new Event("anser-translation-config-changed"),
                          );
                          toast.success(
                            t("ai.settings.translationCacheCleared"),
                          );
                        })
                        .catch((error) => toast.error(String(error)))
                        .finally(() => setOperation(null));
                    }}
                  >
                    <ButtonLabel
                      reserve={[
                        t("ai.settings.clearTranslationCache"),
                        t("common.clearing"),
                      ]}
                      reserveIcon
                      icon={
                        clearingCache && (
                          <LoaderCircle className="animate-spin" />
                        )
                      }
                    >
                      {clearingCache
                        ? t("common.clearing")
                        : t("ai.settings.clearTranslationCache")}
                    </ButtonLabel>
                  </Button>
                </div>
              </Field>
            </FieldGroup>
          </section>
          <div className="settings-form-actions">
            {ready && (
              <span
                className="text-xs text-muted-foreground"
                aria-live="polite"
              >
                {dirty
                  ? t("common.unsaved")
                  : translationConfigured
                    ? t("ai.settings.saved")
                    : t("ai.settings.notConfigured")}
              </span>
            )}
            <Button
              type="submit"
              variant={dirty ? "default" : "outline"}
              aria-busy={saving}
              disabled={
                !ready || busy || !config.baseUrl.trim() || !config.model.trim()
              }
            >
              <ButtonLabel
                reserve={[
                  t("ai.settings.saveModelSettings"),
                  t("ai.settings.testingSaving"),
                ]}
                reserveIcon
                icon={
                  saving && (
                    <LoaderCircle
                      data-icon="inline-start"
                      className="animate-spin"
                    />
                  )
                }
              >
                {saving
                  ? t("ai.settings.testingSaving")
                  : t("ai.settings.saveModelSettings")}
              </ButtonLabel>
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  );
}
