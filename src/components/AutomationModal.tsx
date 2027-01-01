import { Alert, Button, Input, Modal, Space, Typography, message } from "antd";
import { useEffect, useRef, useState } from "react";
import { generateAutomation, type AutomationDraft } from "../services/scheduler";
import type { SchedulerCapabilities } from "../types/scheduler";
import { friendlyError } from "../utils/errors";

interface AutomationModalProps {
  open: boolean;
  capabilities: SchedulerCapabilities;
  onCancel: () => void;
  onManual: () => void;
  onGenerated: (draft: AutomationDraft) => void;
}

export function AutomationModal({ open, capabilities, onCancel, onManual, onGenerated }: AutomationModalProps) {
  const [prompt, setPrompt] = useState("");
  const [generating, setGenerating] = useState(false);
  const [generationError, setGenerationError] = useState<string>();

  // The parent keeps this component mounted between modal sessions.
  const pending = useRef<symbol | null>(null);
  useEffect(() => () => {
    pending.current = null;
  }, []);

  function invalidateDraft() {
    pending.current = null;
    setGenerating(false);
    setGenerationError(undefined);
  }

  function switchToManual() {
    invalidateDraft();
    onManual();
  }

  async function generate() {
    if (!open || pending.current) return;
    if (!prompt.trim()) {
      message.warning(`先说说你想让 ${capabilities.computerLabel} 自动做什么`);
      return;
    }
    setGenerationError(undefined);
    const request = Symbol();
    pending.current = request;
    setGenerating(true);
    try {
      const draft = await generateAutomation(prompt);
      if (pending.current !== request) return;
      onGenerated(draft);
      setPrompt("");
      message.success("自动化草稿已经搭好了");
    } catch (error) {
      if (pending.current === request) setGenerationError(friendlyError(error));
    } finally {
      if (pending.current === request) {
        pending.current = null;
        setGenerating(false);
      }
    }
  }

  return (
    <Modal
      open={open}
      title="新建任务"
      width={560}
      footer={
        <Space>
          <Button onClick={switchToManual}>手动填写</Button>
          <Button type="primary" loading={generating} onClick={generate}>
            继续
          </Button>
        </Space>
      }
      onCancel={() => {
        invalidateDraft();
        onCancel();
      }}
      destroyOnHidden
    >
      <div className="automation-composer">
        <div>
          <Typography.Title level={4}>描述要自动完成的事情</Typography.Title>
          <Typography.Paragraph type="secondary">可以写上运行时间。下一步会先生成草稿供你检查。</Typography.Paragraph>
        </div>
        <Input.TextArea
          value={prompt}
          autoFocus
          autoSize={{ minRows: 4, maxRows: 8 }}
          placeholder={`例如：每天晚上 11 点，把下载目录里超过 30 天的安装包移到${capabilities.trashLabel}，完成后发一条通知。`}
          onChange={(event) => {
            setPrompt(event.target.value);
            invalidateDraft();
          }}
        />
        {generationError && (
          <Alert
            type="error"
            showIcon
            title="AI 草稿生成失败"
            description={generationError}
            action={
              <Button size="small" onClick={switchToManual}>
                改为手动填写
              </Button>
            }
          />
        )}
      </div>
    </Modal>
  );
}
