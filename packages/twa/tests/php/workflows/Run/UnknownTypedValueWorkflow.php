<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownTypedValueWorkflow
{
    private int $count = 0;

    #[WorkflowMethod('UnknownTypedValue')]
    public function run()
    {
        $this->count = yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('load');
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [$this->twice(yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('load'))]);

        return 'done';
    }

    private function twice(int $value): string
    {
        return \json_decode('"' . $value . '"');
    }
}
