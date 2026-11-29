<?php

declare(strict_types=1);

use Temporal\FeatureParity\Backtest\BacktestCase;

return [
    new BacktestCase('php', '854d509f', 'enums.v1.WorkflowExecutionStatus.WORKFLOW_EXECUTION_STATUS_PAUSED', 'Paused status (#860)'),
    new BacktestCase('php', '345592f6', 'workflowservice.v1.RequestCancelWorkflowExecutionRequest.reason', 'client cancel reason (#567)'),
    new BacktestCase('php', '7170f159', 'common.v1.Priority.fairness_key', 'priority fairness'),
    new BacktestCase('php', '7170f159', 'common.v1.Priority.fairness_weight', 'priority fairness'),
    new BacktestCase('php', 'd14d66c1', 'workflowservice.v1.StartWorkflowExecutionRequest.versioning_override', 'versioning override'),
    new BacktestCase('php', 'd14d66c1', 'workflow.v1.VersioningOverride.pinned', 'versioning override'),
    new BacktestCase('php', '1c72bc7b', 'failure.v1.ApplicationFailureInfo.category', 'application failure category'),
    new BacktestCase('php', '65244964', 'enums.v1.ApplicationErrorCategory.APPLICATION_ERROR_CATEGORY_BENIGN', 'application error category enum'),
    new BacktestCase('php', '7d47f33c', 'WorkflowService.StartActivityExecution', 'standalone activities (#844)'),
];
