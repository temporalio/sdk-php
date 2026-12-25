<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownModifyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        yield $shop->order();
        $day = (new \DateTimeImmutable())->modify('+1 day');

        return $day->format('Y');
    }
}
