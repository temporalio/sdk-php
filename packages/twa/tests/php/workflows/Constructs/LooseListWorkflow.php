<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LooseListWorkflow
{
    #[WorkflowMethod]
    public function run(array $names, array $numbers, string $name, int $number)
    {
        $found = [in_array($name, $names), in_array('absent', $names), in_array($number, $numbers), in_array(9, $numbers)];
        $names[] = 'late';

        return [$found, in_array('late', $names)];
    }
}
