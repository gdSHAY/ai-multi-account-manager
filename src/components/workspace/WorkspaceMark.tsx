import applicationIcon from '../../assets/icons/ryb-switch-icon.svg';

/** Use RYB-Switch custom iOS squircle icon across workspace views. */
export function WorkspaceMark({ size = 34 }: { size?: number }) {
  return <img className="workspace-mark" src={applicationIcon} width={size} height={size}
    alt="RYB-Switch" aria-hidden="true" draggable={false} />;
}
