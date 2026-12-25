<?php

declare(strict_types=1);

namespace App\Claims;

use Carbon\CarbonInterval;
use Temporal\DataConverter\Type;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LibraryCallsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(CarbonInterval::seconds(5)->divide(0));
        $type = new Type('int');

        return [config('order'), config('order'), $type->isClass(), \strtolower('A'), \time()];
    }
}
