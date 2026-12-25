<?php

declare(strict_types=1);

namespace Example\Names;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Mapped
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        yield Promise::all(array_map(static fn(string $kind) => $activities->execute("send_$kind"), ['mail', 'text']));

        return 'done';
    }
}
