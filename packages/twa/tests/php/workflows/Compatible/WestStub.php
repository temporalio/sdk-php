<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WestStub
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $options = ActivityOptions::new()->withActivityId('west')->withStartToCloseTimeout(10);
        $stub = Workflow::newUntypedActivityStub($options);
        yield $stub->execute('alpha', [1], 'int');
    }
}
