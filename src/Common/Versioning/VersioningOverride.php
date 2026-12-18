<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Common\Versioning;

use Temporal\Api\Deployment\V1\WorkerDeploymentVersion as WorkerDeploymentVersionMessage;
use Temporal\Api\Workflow\V1\VersioningOverride as VersioningOverrideMessage;
use Temporal\Api\Workflow\V1\VersioningOverride\OneTimeOverride;
use Temporal\Api\Workflow\V1\VersioningOverride\PinnedOverride;

/**
 * Represents the override of a worker's versioning behavior for a workflow execution.
 *
 * @since SDK 2.16.0
 * @since RoadRunner 2025.1.3
 */
final class VersioningOverride
{
    private function __construct(
        public readonly VersioningBehavior $behavior,
        public readonly ?WorkerDeploymentVersion $version = null,
        public readonly bool $oneTime = false,
    ) {}

    /**
     * The Workflow will be pinned to a specific deployment version.
     */
    public static function pinned(WorkerDeploymentVersion $version): self
    {
        return new self(
            VersioningBehavior::Pinned,
            $version,
        );
    }

    /**
     * The Workflow will auto-upgrade to the current deployment version on the next workflow task.
     */
    public static function autoUpgrade(): self
    {
        return new self(
            VersioningBehavior::AutoUpgrade,
        );
    }

    public static function oneTime(WorkerDeploymentVersion $targetVersion): self
    {
        return new self(
            VersioningBehavior::Pinned,
            $targetVersion,
            oneTime: true,
        );
    }

    /**
     * @internal
     * @psalm-suppress ArgumentTypeCoercion
     */
    public static function fromProto(VersioningOverrideMessage $message): ?self
    {
        $pinnedVersion = $message->getPinned()?->getVersion();
        $targetVersion = $message->getOneTime()?->getTargetDeploymentVersion();

        return match (true) {
            $pinnedVersion !== null => self::pinned(
                WorkerDeploymentVersion::new($pinnedVersion->getDeploymentName(), $pinnedVersion->getBuildId()),
            ),
            $targetVersion !== null => self::oneTime(
                WorkerDeploymentVersion::new($targetVersion->getDeploymentName(), $targetVersion->getBuildId()),
            ),
            $message->getAutoUpgrade() => self::autoUpgrade(),
            default => self::fromLegacyProto($message),
        };
    }

    /**
     * @internal
     * @psalm-suppress DeprecatedMethod
     */
    public function toProto(): VersioningOverrideMessage
    {
        $message = new VersioningOverrideMessage();
        if ($this->version === null) {
            return $message->setBehavior($this->behavior->value)->setAutoUpgrade(true);
        }

        $version = (new WorkerDeploymentVersionMessage())
            ->setDeploymentName($this->version->deploymentName)
            ->setBuildId($this->version->buildId);

        return $this->oneTime
            ? $message->setOneTime((new OneTimeOverride())->setTargetDeploymentVersion($version))
            : $message
                ->setBehavior($this->behavior->value)
                ->setPinnedVersion((string) $this->version)
                ->setPinned((new PinnedOverride())->setBehavior($this->behavior->value)->setVersion($version));
    }

    /**
     * @psalm-suppress ArgumentTypeCoercion, DeprecatedMethod
     */
    private static function fromLegacyProto(VersioningOverrideMessage $message): ?self
    {
        $behavior = VersioningBehavior::tryFrom($message->getBehavior());
        $version = $message->getPinnedVersion();
        $deployment = $message->getDeployment();

        return match (true) {
            $behavior === VersioningBehavior::AutoUpgrade => self::autoUpgrade(),
            $behavior !== VersioningBehavior::Pinned => null,
            \str_contains($version, '.') => self::pinned(WorkerDeploymentVersion::fromString($version)),
            $deployment !== null => self::pinned(
                WorkerDeploymentVersion::new($deployment->getSeriesName(), $deployment->getBuildId()),
            ),
            default => null,
        };
    }
}
