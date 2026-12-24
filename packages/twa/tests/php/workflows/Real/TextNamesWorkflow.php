<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TextNamesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();
        $names = yield $activities->names();
        foreach (array_filter($names, is_string(...)) as $name) {
            yield $activities->report($name);
        }
    }
}
