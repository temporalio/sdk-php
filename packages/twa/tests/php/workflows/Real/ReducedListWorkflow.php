<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReducedListWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $chunks = [['a', 'b'], ['b']];
        $names = $chunks === [] ? [] : array_values(array_unique(array_merge(...$chunks)));
        if ($chunks !== []) {
            $names = array_values(array_diff($names, ['b']));
        }
        if (count($names) > 1) {
            yield Shop::activities()->deploy();
        }

        return 'done';
    }
}
