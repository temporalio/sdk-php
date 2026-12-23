<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ClonedLabel
{
    public function __construct(public string $name)
    {
    }
}

#[WorkflowInterface]
final class ClonedObjectWorkflow
{
    #[WorkflowMethod('ClonedObject')]
    public function run()
    {
        $copy = clone new ClonedLabel('a');
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [$copy->name]);

        return 'done';
    }
}
