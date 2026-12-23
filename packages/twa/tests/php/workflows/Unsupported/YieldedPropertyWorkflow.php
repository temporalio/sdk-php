<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class YieldedPropertyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $page = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('load');
        yield $page->cursor;

        return 'done';
    }
}
