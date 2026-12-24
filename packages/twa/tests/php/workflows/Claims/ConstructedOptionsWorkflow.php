<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\ShopActivity;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConstructedOptionsWorkflow
{
    private ActivityProxy|ShopActivity $shop;

    public function __construct()
    {
        $this->shop = Workflow::newActivityStub(
            ShopActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, 0)),
        );
    }

    #[WorkflowMethod]
    public function run()
    {
        return yield $this->shop->order();
    }
}
