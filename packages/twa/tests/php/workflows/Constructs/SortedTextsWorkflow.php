<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedTextsWorkflow
{
    #[WorkflowMethod('SortedTexts')]
    public function run()
    {
                yield Workflow::timer(1);
                $names = ['b', 'a'];
                sort($names);
                $keys = ['b' => 1, 'a' => 2];
                ksort($keys);
                $found = preg_match('/a(b)/', 'ab', $matches);

                return [$names, $keys, $found, $matches, PHP_EOL, M_PI, PHP_INT_SIZE];
    }
}
