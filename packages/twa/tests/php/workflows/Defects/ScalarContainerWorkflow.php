<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ScalarContainerWorkflow
{
    #[WorkflowMethod]
    public function run(int $mode)
    {
        $timer = Workflow::timer(1);
        yield $timer;
        $numbers = ['x' => 5];
        $count = 5;
        $values = [5, [1]];
        $texts = ['ab', [1]];
        $keys = [$timer, 'a'];
        $map = [];
        try {
            if ($mode === 0) {
                $numbers['x']['y'] = 1;
            }
            if ($mode === 1) {
                $count[] = 1;
            }
            if ($mode === 2) {
                $values[0][] = 2;
            }
            if ($mode === 3) {
                $map[$keys[0]] = 1;
            }
            if ($mode === 4) {
                $texts[0][] = 'c';
            }
        } catch (\Error $error) {
            return $error->getMessage();
        }

        return 'written';
    }
}
