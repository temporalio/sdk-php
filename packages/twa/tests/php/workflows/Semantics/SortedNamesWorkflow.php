<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedNamesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $names = ['b', 'a'];
        sort($names);
        if ($names[0] === 'a') {
            yield Shop::activities()->ship();
        }
    }
}
