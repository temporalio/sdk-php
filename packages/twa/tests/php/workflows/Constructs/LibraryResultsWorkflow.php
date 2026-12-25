<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LibraryResultsWorkflow
{
    #[WorkflowMethod('LibraryResults')]
    public function run(array $names)
    {
        yield Workflow::timer(1);
        $numbers = [3, 1, 2];
        sort($numbers);

        return [
            [trim(' a '), strtolower('A'), implode(',', $names), sprintf('%05d', 7), strlen('abc'), str_contains('abc', 'b')],
            [range(1, 3), array_sum([1, 2]), in_array('a', $names, true), array_unique($names), array_slice($names, 0, 1), end($names)],
            [array_fill_keys(['a', 'b'], 0), array_chunk($names, 2), count($numbers), array_key_exists('a', ['a' => 1])],
        ];
    }
}
