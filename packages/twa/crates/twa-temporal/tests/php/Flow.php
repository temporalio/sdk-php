<?php

declare(strict_types=1);

namespace Greetings\Flow;

use Carbon\CarbonInterval;
use Greetings\Ceremony;
use Greetings\Greeter;
use Greetings\LocalGreeter;
use Greetings\Translator;
use React\Promise\Deferred;
use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Activity\LocalActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ContinueAsNewOptions;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\Saga;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Flow
{
    #[WorkflowMethod]
    public function run()
    {
        BODY;
    }
}
