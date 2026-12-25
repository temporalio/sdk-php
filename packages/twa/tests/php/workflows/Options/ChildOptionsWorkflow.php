<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Common\IdReusePolicy;
use Temporal\Common\Priority;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ChildWorkflowOptions::new()
            ->withNamespace('default')
            ->withWorkflowId('child')
            ->withTaskQueue('queue')
            ->withWorkflowExecutionTimeout(50)
            ->withWorkflowRunTimeout(50)
            ->withWorkflowTaskTimeout(5)
            ->withChildWorkflowCancellationType(ChildWorkflowCancellationType::WaitCancellationCompleted)
            ->withWorkflowIdReusePolicy(IdReusePolicy::AllowDuplicate)
            ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
            ->withMemo(['key' => 'value'])
            ->withSearchAttributes(['CustomKeywordField' => 'value'])
            ->withParentClosePolicy(ParentClosePolicy::Abandon)
            ->withStaticSummary('summary')
            ->withStaticDetails('details')
            ->withPriority(Priority::new());

        return yield Workflow::executeChildWorkflow('Child', [], $options, 'int');
    }
}
