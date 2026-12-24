<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GroupedNamesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();
        $plan = yield $activities->plan();
        foreach ($plan->groups as $group) {
            foreach ($group as $name) {
                yield $activities->report($name);
            }
        }
    }
}
