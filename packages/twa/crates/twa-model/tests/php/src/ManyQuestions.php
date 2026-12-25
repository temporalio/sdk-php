<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ManyQuestions
{
    #[WorkflowMethod]
    public function run(\Countable $names)
    {
        $found = 0;
        for ($index = 0; $index < 20; ++$index) {
            if ($names->count() === $index) {
                ++$found;
            }
        }

        return $found;
    }
}
